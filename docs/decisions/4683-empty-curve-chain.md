## #4683 - Refuse a picked drive curve with fewer than two points

Check each drive curve after consecutive repeats collapse and before reading
its endpoints. Refuse the pick with the chain number if fewer than two
points remain. Use the current point tolerance so that validation and the
curve walk use the same points.

Moving the endpoint read alone would stop the panic but could still skip
a short chain and return a partial path. A check on the raw point count
would miss chains that collapse to one point. The refusal changes no
curve-walk rules. To change this behavior later, update the validation
and the test for an incomplete pick together.
