//! A recording's frames and files, through the `ffmpeg` tools: what it is
//! (`probe`), its frames as pixels (`decode`), and writing the clip
//! (`export`, with `mkv` carrying the frames' times to the encoder).

pub mod decode;
pub mod export;
pub mod mkv;
pub mod probe;
