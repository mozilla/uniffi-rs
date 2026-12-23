import java.time.Duration
import uniffi.ext_types_renamed.externalDuration
import uniffi.uniffi_bindgen_tests.roundtripDuration

// Both packages return Duration through the same static lift.
val duration = Duration.ofSeconds(42)
check(externalDuration() == duration)
check(roundtripDuration(duration) == duration)
