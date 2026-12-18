# Recover COSMIC Greeter sign-in

Automatic login gives people with physical access a desktop session for the
selected account on boot. Essentials changes only `initial_session` for the
calling account in the stock COSMIC Greeter configuration. The helper saves the
original file beside the configuration before writing the change.

If you can open Essentials, choose **System → Automatic login → Review disable**,
then authenticate and reboot.

If the graphical session is unavailable, use a local text console such as
**Ctrl+Alt+F3** and sign in. Check the available backups and select the one
immediately before the change you want to undo.

```sh
sudo ls -lt /etc/greetd/cosmic-greeter.toml.essentials-*.bak
sudoedit /etc/greetd/cosmic-greeter.toml
```

Remove the `[initial_session]` section and its keys to disable automatic login.
Review the old configuration in the selected backup if you need to restore an
earlier custom setup. Reboot to apply the change. Restarting the display manager
terminates graphical sessions.
