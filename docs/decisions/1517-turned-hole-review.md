## #1517 - Review ambiguous hole lists in old turned setups

Save the part alignment with the operation's hole list. When a turned
setup lacks a matching record and more than one hole could be the one
picked, hold the operation for review. Keep the existing checks for places
that miss the part. Save a confirmed list with its current alignment so the
same question does not return on every open.

Two identical through holes can swap positions in half a turn. Finding one
hole at the saved coordinates proves neither which hole was picked nor
whether the list followed the turn. Increasing the search tolerance cannot
recover that information. Asking on every old file would also flag parts
that never moved. An old file returned to As modelled with no trace of a
turn is indistinguishable from one that never turned, so both stay clear
of this new question.

Changing this later to track each hole individually would require stable
feature identities, another project migration and checks across model
replacement. Existing files would still need a decision for ambiguous picks.
