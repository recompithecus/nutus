//! A secret in the Secret Service's encrypted session, and gnome-keyring's
//! own calls that take a keyring's password that way:
//! `org.gnome.keyring.InternalUnsupportedGuiltRiddenInterface`
//! (`CreateWithMasterPassword`, `UnlockWithMasterPassword`,
//! `ChangeWithMasterPassword`). They are gnome-keyring's alone: another
//! daemon answers `UnknownMethod`, and the callers say so.

use std::collections::HashMap;

use denial_keyring::session::{ALGORITHM, Sealed, Session};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zeroize::Zeroizing;

use super::{NAME, ROOT, Result, error, service};

const INTERNAL: &str = "org.gnome.keyring.InternalUnsupportedGuiltRiddenInterface";

/// An open encrypted session; closed when dropped.
pub(super) struct Channel<'a> {
    bus: &'a Connection,
    session: Session,
    pub(super) path: OwnedObjectPath,
}

/// A secret as the Secret Service carries it: (session, parameters, value,
/// content type).
pub(super) type Wire = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

impl<'a> Channel<'a> {
    pub(super) fn open(bus: &'a Connection) -> Result<Self> {
        let mut session = Session::new().map_err(error)?;
        let (output, path): (OwnedValue, OwnedObjectPath) = service(bus)?
            .call(
                "OpenSession",
                &(ALGORITHM, Value::from(session.public().to_vec())),
            )
            .map_err(error)?;
        let theirs: Vec<u8> = output.try_into().map_err(error)?;
        session.open(&theirs).map_err(error)?;
        Ok(Self { bus, session, path })
    }

    pub(super) fn seal(&self, secret: &[u8], content_type: &str) -> Result<Wire> {
        let sealed = self.session.seal(secret).map_err(error)?;
        Ok((
            self.path.clone(),
            sealed.iv,
            sealed.value,
            content_type.to_owned(),
        ))
    }

    pub(super) fn unseal(&self, wire: &Wire) -> Result<Zeroizing<Vec<u8>>> {
        let sealed = Sealed {
            iv: wire.1.clone(),
            value: wire.2.clone(),
        };
        self.session.unseal(&sealed).map_err(error)
    }

    fn internal(&self) -> Result<Proxy<'static>> {
        Proxy::new(self.bus, NAME, ROOT, INTERNAL).map_err(error)
    }

    /// A keyring labelled `label` (its id follows the label) with `password`.
    pub(super) fn create(&self, label: &str, password: &str) -> Result<OwnedObjectPath> {
        let properties = HashMap::from([(
            "org.freedesktop.Secret.Collection.Label",
            Value::from(label),
        )]);
        self.internal()?
            .call(
                "CreateWithMasterPassword",
                &(properties, self.seal(password.as_bytes(), "text/plain")?),
            )
            .map_err(missing)
    }

    pub(super) fn unlock(&self, collection: &OwnedObjectPath, password: &str) -> Result<()> {
        self.internal()?
            .call::<_, _, ()>(
                "UnlockWithMasterPassword",
                &(collection, self.seal(password.as_bytes(), "text/plain")?),
            )
            .map_err(missing)
    }

    /// The keyring's password from `old` to `new`; its items stay.
    pub(super) fn change(&self, collection: &OwnedObjectPath, old: &str, new: &str) -> Result<()> {
        self.internal()?
            .call::<_, _, ()>(
                "ChangeWithMasterPassword",
                &(
                    collection,
                    self.seal(old.as_bytes(), "text/plain")?,
                    self.seal(new.as_bytes(), "text/plain")?,
                ),
            )
            .map_err(missing)
    }
}

impl Drop for Channel<'_> {
    fn drop(&mut self) {
        let _ = self.bus.call_method(
            Some(NAME),
            self.path.as_str(),
            Some("org.freedesktop.Secret.Session"),
            "Close",
            &(),
        );
    }
}

/// The error a caller can show: a refused password, or a daemon without
/// gnome-keyring's own calls.
pub(super) const REFUSED: &str = "The password was refused";
pub(super) const UNSUPPORTED: &str = "This keyring service cannot change its password";

fn missing(e: zbus::Error) -> String {
    match &e {
        zbus::Error::MethodError(name, _, _)
            if name.as_str() == "org.freedesktop.DBus.Error.UnknownMethod" =>
        {
            UNSUPPORTED.to_owned()
        }
        zbus::Error::MethodError(name, _, _)
            if name.as_str() == "org.gnome.keyring.Error.Denied" =>
        {
            REFUSED.to_owned()
        }
        _ => error(e),
    }
}

/// The object path of the keyring with id `id`.
pub(super) fn collection_path(id: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(format!("{ROOT}/collection/{id}")).expect("an id is a path element")
}

/// Whether the keyring with this path exists.
pub(super) fn exists(bus: &Connection, path: &OwnedObjectPath) -> Result<bool> {
    let all: Vec<OwnedObjectPath> = service(bus)?.get_property("Collections").map_err(error)?;
    Ok(all.contains(path))
}
