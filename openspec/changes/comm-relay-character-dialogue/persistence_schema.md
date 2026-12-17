# Persistence Schema
Store enabled, endpoint, activation and keyword as JSON beside config.yaml. One writer serializes replacements. Missing or corrupt data defaults off. Keep the token in OS credentials scoped by server. Never export it. No profile migration. Older versions ignore this file. Remove preferences and OS entry for cleanup. Catalogue and recent results stay in RAM.
The optional name_accuracy field accepts strict, balanced or soft. Missing fields default to balanced.
