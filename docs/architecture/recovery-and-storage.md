# Recovery contract and storage

Use a trusted, idle project and keep independent backups. A checkpoint walks files over time.
Size and modification-time checks catch some concurrent changes. A writer can still
change files between reads or replace a checked path before use. Stop agents before recovery.
No authenticated metadata, transactional multi-file restore or OS isolation is provided.

| Entry | Capture and restore |
|---|---|
| Regular files including empty, binary, untracked and Git-ignored files | SHA-256 blobs, subject to configuration |
| Paths | UTF-8 relative names, including Unicode and spaces. Avoid case aliases, backslashes and nonportable names |
| File modes | Unix executable flag only. Ownership, ACLs and exact modes are outside the contract |
| Directories | Created as needed. Empty directories are omitted |
| Symlinks and special entries | Skipped during capture. Inspect unsupported_paths in checkpoint JSON |
| Hard links | Independent entries. Restore uses new inodes |
| Git | .git metadata excluded. Nested repository working files may be captured. No Git reset or index updates |
| Sensitive files | Defaults skip .env, .env.*, *.pem and *.key. Other credentials can be copied |
| Large files | Above 50 MiB by default skipped. Configure storage.max_file_size_bytes |
| Rename and deletion | Diff reports additions and deletions. Restore recreates missing target files and preserves new paths |

Under .lifeline/store, manifests reference blobs by digest. Publication uses temporary
files and hard links. Lifeline does not rewrite a published manifest. Local writers
can still tamper with files. Verify checks structure and blob integrity. It cannot
authenticate the original snapshot. GC checks references before deleting orphan blobs.
It cannot reconstruct lost manifests. Interrupted writes may leave temporary files.

Restore validates the target and builds a plan. Dry runs stop here. Applying saves a
recovery checkpoint and an applying journal before replacing individual files.
There is no additional confirmation. After interruption, stop writers, preserve the
tree and metadata, inspect store/journal and verify the recovery_checkpoint ID.
Preview that ID with restore --dry-run and use --path for selected files.
Undo uses completed journals and can remove unchanged recreated files.
Acceptance keeps original-only edits and workspace deletions in the original, stops
on conflicts and saves a checkpoint before copying. Recover acceptance manually
using that checkpoint. Discard deletes workspace contents including unsaved edits.

Run starts a direct child in the project root. The wrapper does not guarantee signal
forwarding or a final checkpoint after abrupt termination. Inspect sessions and
history for the starting checkpoint. Workspace copies are separate from Git worktrees.
