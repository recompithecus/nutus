//! Removable drives, from UDisks2 on the system bus: each filesystem on a
//! drive that can be removed, mounted or not, with its label and, while it
//! is mounted, its free space. A thread reads them and reads them again on
//! every change UDisks2 signals; a drive that is not mounted is mounted when
//! it is opened (UDisks2's own Polkit rule lets the active session).

use std::collections::HashMap;
use std::path::PathBuf;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

const SERVICE: &str = "org.freedesktop.UDisks2";
const ROOT: &str = "/org/freedesktop/UDisks2";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";

/// One filesystem on a removable drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Its UDisks2 object, to mount it.
    pub object: String,
    pub name: String,
    /// Where it is mounted, if it is, and the space left there.
    pub mount: Option<PathBuf>,
    pub free: Option<u64>,
}

type Properties = HashMap<String, OwnedValue>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

fn text(properties: &Properties, key: &str) -> String {
    properties
        .get(key)
        .and_then(|value| String::try_from(value.clone()).ok())
        .unwrap_or_default()
}

fn flag(properties: &Properties, key: &str) -> bool {
    properties
        .get(key)
        .and_then(|value| bool::try_from(value.clone()).ok())
        .unwrap_or(false)
}

fn bytes_text(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// The removable drives' filesystems in `objects`, as UDisks2 describes
/// them, by name.
pub fn drives(objects: &Objects) -> Vec<Drive> {
    let mut found: Vec<Drive> = objects
        .iter()
        .filter_map(|(path, interfaces)| {
            let block = interfaces.get(BLOCK)?;
            let filesystem = interfaces.get(FILESYSTEM)?;
            if flag(block, "HintIgnore") || flag(block, "HintSystem") {
                return None;
            }
            let drive_path = block
                .get("Drive")
                .and_then(|value| OwnedObjectPath::try_from(value.clone()).ok())?;
            let drive = objects.get(&drive_path)?.get(DRIVE)?;
            if !(flag(drive, "Removable") || flag(drive, "MediaRemovable")) {
                return None;
            }
            let mounts: Vec<Vec<u8>> = filesystem
                .get("MountPoints")
                .and_then(|value| Vec::<Vec<u8>>::try_from(value.clone()).ok())
                .unwrap_or_default();
            let mount = mounts.first().map(|bytes| PathBuf::from(bytes_text(bytes)));
            let name = [
                text(block, "IdLabel"),
                text(drive, "Model"),
                text(drive, "Vendor"),
            ]
            .into_iter()
            .map(|name| name.trim().to_owned())
            .find(|name| !name.is_empty())
            .unwrap_or_else(|| "Drive".to_owned());
            Some(Drive {
                object: path.to_string(),
                name,
                mount,
                free: None,
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.object.cmp(&b.object)));
    found
}

fn read(connection: &Connection) -> zbus::Result<Vec<Drive>> {
    let manager = Proxy::new(
        connection,
        SERVICE,
        ROOT,
        "org.freedesktop.DBus.ObjectManager",
    )?;
    let objects: HashMap<OwnedObjectPath, HashMap<String, Properties>> =
        manager.call("GetManagedObjects", &())?;
    let mut found = drives(&objects);
    for drive in &mut found {
        drive.free = drive.mount.as_deref().and_then(super::places::free_bytes);
    }
    Ok(found)
}

/// The drives now and after every change, while the receiver is kept;
/// nothing where the system bus or UDisks2 is not there.
pub fn follow() -> Option<async_channel::Receiver<Vec<Drive>>> {
    let connection = Connection::system().ok()?;
    let first = read(&connection).ok()?;
    let (sender, receiver) = async_channel::unbounded();
    sender.try_send(first).ok()?;
    std::thread::Builder::new()
        .name("drives".to_owned())
        .spawn(move || {
            let Ok(rule) = zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender(SERVICE)
                .and_then(|rule| rule.path_namespace(ROOT))
                .map(|rule| rule.build())
            else {
                return;
            };
            let Ok(signals) =
                zbus::blocking::MessageIterator::for_match_rule(rule, &connection, None)
            else {
                return;
            };
            let mut last = None;
            for _ in signals {
                let Ok(drives) = read(&connection) else {
                    continue;
                };
                if last.as_ref() == Some(&drives) {
                    continue;
                }
                last = Some(drives.clone());
                if sender.send_blocking(drives).is_err() {
                    break;
                }
            }
        })
        .ok()?;
    Some(receiver)
}

/// Mounts the filesystem `object` and says where. Blocks.
pub fn mount(object: &str) -> zbus::Result<PathBuf> {
    let connection = Connection::system()?;
    let filesystem = Proxy::new(&connection, SERVICE, object.to_owned(), FILESYSTEM)?;
    let options: HashMap<&str, OwnedValue> = HashMap::new();
    let path: String = filesystem.call("Mount", &(options,))?;
    Ok(PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use zbus::zvariant::Value;

    use super::*;

    fn owned(value: Value<'_>) -> OwnedValue {
        OwnedValue::try_from(value).unwrap()
    }

    fn props(entries: Vec<(&str, Value<'static>)>) -> Properties {
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), owned(value)))
            .collect()
    }

    fn path(text: &str) -> OwnedObjectPath {
        OwnedObjectPath::try_from(text).unwrap()
    }

    #[test]
    fn only_removable_drives_with_filesystems_are_listed() {
        let usb = "/org/freedesktop/UDisks2/drives/Kingston";
        let ufs = "/org/freedesktop/UDisks2/drives/UFS";
        let mut objects: Objects = HashMap::new();
        objects.insert(
            path(usb),
            HashMap::from([(
                DRIVE.to_owned(),
                props(vec![
                    ("Removable", Value::from(true)),
                    ("Model", Value::from("DataTraveler")),
                ]),
            )]),
        );
        objects.insert(
            path(ufs),
            HashMap::from([(
                DRIVE.to_owned(),
                props(vec![("Removable", Value::from(false))]),
            )]),
        );
        let mounted = b"/run/media/simon/KINGSTON\0".to_vec();
        objects.insert(
            path("/org/freedesktop/UDisks2/block_devices/sda1"),
            HashMap::from([
                (
                    BLOCK.to_owned(),
                    props(vec![
                        ("IdLabel", Value::from("KINGSTON")),
                        (
                            "Drive",
                            Value::from(zbus::zvariant::ObjectPath::try_from(usb).unwrap()),
                        ),
                    ]),
                ),
                (
                    FILESYSTEM.to_owned(),
                    props(vec![("MountPoints", Value::from(vec![mounted]))]),
                ),
            ]),
        );
        objects.insert(
            path("/org/freedesktop/UDisks2/block_devices/sda2"),
            HashMap::from([
                (
                    BLOCK.to_owned(),
                    props(vec![
                        ("IdLabel", Value::from("")),
                        (
                            "Drive",
                            Value::from(zbus::zvariant::ObjectPath::try_from(usb).unwrap()),
                        ),
                    ]),
                ),
                (
                    FILESYSTEM.to_owned(),
                    props(vec![("MountPoints", Value::from(Vec::<Vec<u8>>::new()))]),
                ),
            ]),
        );
        objects.insert(
            path("/org/freedesktop/UDisks2/block_devices/sdb19"),
            HashMap::from([
                (
                    BLOCK.to_owned(),
                    props(vec![
                        ("IdLabel", Value::from("root")),
                        (
                            "Drive",
                            Value::from(zbus::zvariant::ObjectPath::try_from(ufs).unwrap()),
                        ),
                    ]),
                ),
                (
                    FILESYSTEM.to_owned(),
                    props(vec![("MountPoints", Value::from(vec![b"/\0".to_vec()]))]),
                ),
            ]),
        );
        assert_eq!(
            drives(&objects),
            [
                Drive {
                    object: "/org/freedesktop/UDisks2/block_devices/sda2".into(),
                    name: "DataTraveler".into(),
                    mount: None,
                    free: None,
                },
                Drive {
                    object: "/org/freedesktop/UDisks2/block_devices/sda1".into(),
                    name: "KINGSTON".into(),
                    mount: Some(PathBuf::from("/run/media/simon/KINGSTON")),
                    free: None,
                },
            ]
        );
    }
}
