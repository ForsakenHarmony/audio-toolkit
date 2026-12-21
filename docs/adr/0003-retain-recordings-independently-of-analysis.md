# Keep the recording if analysis fails

You may only get one chance to measure a loudspeaker in a particular room or position. The project keeps the original samples and metadata as soon as recording finishes. You can retry a failed analysis or run a different one later without repeating the sweep. Neither analysis nor editing changes the recording.

Recording finishes when the coordinator accepts the last block. A later Stop cannot discard it. If the response extends beyond the recorded tail, retrying analysis cannot recover the missing samples. Keep the original recording and explain how to capture another sweep with a longer tail.
