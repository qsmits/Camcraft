## #7637 - Show the holder that survives an update (S9)

Keep the existing import rule. Missing holder and cutter records leave
the fitted geometry in place and the fit checks still apply. The prompt
names what stays, shows incoming geometry and gives a read-only answer
when no change can land. Removing a holder on the strength of an omitted
record could change the collision envelope. A future option to clear it
would require explicit intent, validation and undo in the import command.
