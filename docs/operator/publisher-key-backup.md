# Portable backup of the update-signing keys

The publisher store in `%USERPROFILE%/.relay-publisher` is protected with
Windows current-user DPAPI. That means it can only be opened by the **same
Windows user on the same PC**. Copying the `.dpapi` files to another disk is
therefore *not* a recovery plan: on a new PC or user they cannot be opened.

`export-backup` writes a single file that is wrapped under a passphrase instead
of DPAPI, so it can be restored on any Windows PC or user who knows the
passphrase. That is a real off-machine backup. If the PC is lost and no such
backup exists, everyone has to reinstall Relay to keep getting updates.

The backup contains the two root keys and the three online role keys. Guard the
file **and** the passphrase, and keep them apart (for example the file on a USB
stick, the passphrase in a password manager). Anyone with both can sign updates.

## Make a backup (run on the PC that has the store, e.g. "Ben")

```
python scripts/publish-updates.py export-backup ^
  --store C:/private/relay-publisher ^
  --output E:/relay-signing-backup.relaybackup
```

- `--store` is the existing store directory.
- `--output` is a new file to create; point it at removable media.
- You are prompted for a new passphrase twice. It must be at least 12
  characters and cannot be recovered if forgotten.

The passphrase-derived key uses scrypt (~128 MiB), so a lost file resists
offline guessing. The backup never contains your Windows login or any key in
the clear.

## Restore on another PC or user

```
python scripts/publish-updates.py import-backup ^
  --store C:/private/relay-publisher ^
  --input E:/relay-signing-backup.relaybackup
```

- `--store` must be a **new, empty** directory; import never overwrites an
  existing store.
- You are prompted for the passphrase. A wrong passphrase is rejected and
  leaves no store behind.
- On success the store is re-protected with this PC/user's DPAPI, and
  `publish` works exactly as on the original machine.

## Notes

- Making a backup does not change the live store or any published update.
- Two root keys in one backup meet the signing threshold but are not
  independent custody; that is unchanged from the current setup.
- The format is `relay-publisher-aes256gcm-scrypt-v1`
  (`scripts/publisher_backup_crypto.py`), covered by
  `scripts/test_publisher_backup_crypto.py`.
