## #2238 - Validate each immutable face table once per facet count

Reading a body for a pick or a wire overlay used to check every source face, edge and run even after a successful landing. Keep the validation result under the table allocation and the current facet count. The reader still checks that the current model revision and facet count match the landed record. The weak reference allows a replaced table to go away.

Trusting a matching revision alone would let a malformed replacement through. A digest would still visit every face on a warm read. The small bounded cache can repeat validation after eviction. A different table representation would need an equally reliable way to detect a change before reusing a result.
