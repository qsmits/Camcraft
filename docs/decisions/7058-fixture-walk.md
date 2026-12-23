## #7058 - Tell the operator when the fixture check did not run

Keep the reason for an incomplete check in Issues, Checks, the operation
and Post. Leave “Check again” in place and keep all post holds. Only a
completed check can confirm the workholding.

We ruled out treating an error as an empty list of hits. A review hold on
one operation can stop the check before it reaches any fixture. Changing
this later would require updating the shared result and testing all four
views against the same interrupted check.
