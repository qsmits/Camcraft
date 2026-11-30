## #4657 - Windows config-test paths

The two tests affected by #4427 and #4428 now construct expected fixture paths
with `Path::join` and assert each resolved path exactly once. The unrelated-config
test uses the same native-joined fixture path when locating its warning.

This is a fixture-only correction. The production diagnostic code already joins
path components natively; the failures came from tests comparing Windows output
against slash-separated strings. No production behavior or path resolution was
changed.

The alternative of normalizing rendered paths in production was dropped because
it would obscure the platform-native behavior the tests need to verify.
