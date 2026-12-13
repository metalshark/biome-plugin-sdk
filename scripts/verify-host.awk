# The Biome fixture logs a skip on stderr and returns success if it cannot read the guest.
{ print }
/skipped:/ { skipped = 1 }
/^test result: ok[.] 1 passed;/ { passed = 1 }
END {
    if (skipped || !passed) {
        print "Expected the Biome SDK guest fixture to run and pass." > "/dev/stderr"
        exit 1
    }
}
