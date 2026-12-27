The `.service` files use the system profile path on the phone. Keep D-Bus
activation and login startup on the same systemd user unit. The service needs
access to the user bus, npud socket and the user's XDG runtime directory.
