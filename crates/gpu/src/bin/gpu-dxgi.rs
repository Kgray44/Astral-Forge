fn main() -> Result<(), astral_sentinel::v1::Fault> {
    astral_gpu::host::leaf(astral_gpu::Source::Graphics)
}
