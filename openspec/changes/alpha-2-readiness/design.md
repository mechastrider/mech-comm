## Decisions

The controller puts the executor into preview mode for the lifetime of the wizard. Execution still reports matches, including system commands. Leaving the wizard invalidates its listening session and discards queued finals before enabling dispatch.

Reinstallations use a per-model filesystem lock and staging on the target filesystem. The previous installation stays in place during download and extraction. A failed final rename rolls back the backup. The next installation recovers a backup left by an interrupted swap.

Both Windows workflows provision the checksum-pinned SDK matching the locked sys crate outside the Cargo target cache. A desktop PR links the same release target as a push. Manual dispatch or tagging and native device acceptance remain release operator actions.
