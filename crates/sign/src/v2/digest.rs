// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fs::File;
use std::ops::Range;

use rayon::prelude::*;
use reseam_storage::file::FileExt;
use ring::digest::{Context, SHA256};

use crate::error::{Result, invalid, io_at};
use crate::zip_layout::patch_cd_offset;

pub(super) const DIGEST_LEN: usize = 32;
const CHUNK_SIZE: usize = 1 << 20;
const READ_LEN: usize = 16 << 10;
const CHUNK_PREFIX: u8 = 0xa5;
const TOP_PREFIX: u8 = 0x5a;

pub(super) type Digest = [u8; DIGEST_LEN];

pub(super) fn content_digest(
    mut contents: Vec<Digest>,
    central_dir: Vec<Digest>,
    eocd: &[u8],
    contents_len: u32,
) -> Result<Digest> {
    // Android hashes the EOCD with the offset it would have without the signing block.
    let eocd = patch_cd_offset(eocd, contents_len);
    contents.extend(central_dir);
    contents.extend(chunk_digests(&eocd));
    let count = u32::try_from(contents.len())
        .map_err(|_| invalid("APK digest", "chunk count exceeds 32-bit length"))?;
    let mut ctx = Context::new(&SHA256);
    ctx.update(&[TOP_PREFIX]);
    ctx.update(&count.to_le_bytes());
    for chunk in &contents {
        ctx.update(chunk);
    }
    Ok(finish(ctx))
}

pub(super) fn chunk_digests(section: &[u8]) -> Vec<Digest> {
    section.par_chunks(CHUNK_SIZE).map(chunk_digest).collect()
}

pub(super) fn file_chunk_digests(file: &File, section: Range<u64>) -> Result<Vec<Digest>> {
    let len = section.end - section.start;
    let count = usize::try_from(len.div_ceil(CHUNK_SIZE as u64))
        .map_err(|_| invalid("APK digest", "chunk count exceeds address space"))?;
    (0..count)
        .into_par_iter()
        .map(|chunk| {
            let relative = chunk as u64 * CHUNK_SIZE as u64;
            let len = (len - relative).min(CHUNK_SIZE as u64) as usize;
            file_chunk_digest(file, section.start + relative, len)
        })
        .collect()
}

/// The digest of the `len` bytes of `file` at `offset`, one chunk. It is read
/// through a buffer on the stack. Mapping each chunk made the hashing threads
/// queue for the address space, so most of signing was waiting.
fn file_chunk_digest(file: &File, offset: u64, len: usize) -> Result<Digest> {
    let mut ctx = chunk_context(len);
    let mut buffer = [0; READ_LEN];
    for read in (0..len).step_by(READ_LEN) {
        let piece = &mut buffer[..(len - read).min(READ_LEN)];
        let at = offset + read as u64;
        file.read_exact_at(piece, at)
            .map_err(|source| io_at("reading APK digest chunk", at, source))?;
        ctx.update(piece);
    }
    Ok(finish(ctx))
}

fn chunk_digest(chunk: &[u8]) -> Digest {
    let mut ctx = chunk_context(chunk.len());
    ctx.update(chunk);
    finish(ctx)
}

fn chunk_context(len: usize) -> Context {
    let mut ctx = Context::new(&SHA256);
    ctx.update(&[CHUNK_PREFIX]);
    ctx.update(&(len as u32).to_le_bytes());
    ctx
}

fn finish(ctx: Context) -> Digest {
    ctx.finish()
        .as_ref()
        .try_into()
        .expect("SHA-256 produces 32 bytes")
}
