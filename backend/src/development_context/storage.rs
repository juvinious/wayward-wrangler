//! Immutable evidence chunks. Packets carry only a content identity and index hash.
use super::{PAGE, Session, Value, file_bytes, json, sha256};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read, Write},
    path::PathBuf,
};

const CHUNK: usize = 256 * 1024;

fn path(s: &Session, digest: &str) -> Result<PathBuf, String> {
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid evidence digest".into());
    }
    Ok(s.workflow
        .state
        .join("session/context-objects")
        .join(format!("{digest}.blob")))
}

fn put(s: &Session, data: &[u8]) -> Result<String, String> {
    let digest = sha256(data);
    let file = path(s, &digest)?;
    if file.exists() {
        // The caller has freshly derived the exact bytes named by this digest.
        // Repair this cache entry atomically. A read alone can never repair it.
        if file.metadata().map_err(|e| e.to_string())?.len() != data.len() as u64
            || file_bytes(&file)? != data
        {
            crate::execution::write_bytes(&file, data, false)?;
        }
    } else {
        crate::execution::write_bytes(&file, data, true)?;
    }
    Ok(digest)
}

fn get(s: &Session, digest: &str) -> Result<Vec<u8>, String> {
    let bytes = file_bytes(&path(s, digest)?)?;
    if sha256(&bytes) != digest {
        return Err("Immutable evidence object changed; read refused".into());
    }
    Ok(bytes)
}

pub(super) struct Snapshot<'a> {
    session: &'a Session,
    block: Vec<u8>,
    chunks: Vec<String>,
    hash: Sha256,
    size: u64,
    text: bool,
    utf8_tail: Vec<u8>,
}

impl<'a> Snapshot<'a> {
    pub(super) fn new(session: &'a Session) -> Self {
        Self {
            session,
            block: Vec::new(),
            chunks: Vec::new(),
            hash: Sha256::new(),
            size: 0,
            text: true,
            utf8_tail: vec![],
        }
    }

    fn store_block(&mut self) -> Result<(), String> {
        self.hash.update(&self.block);
        self.size += self.block.len() as u64;
        if self.text {
            self.utf8_tail.extend_from_slice(&self.block);
            match std::str::from_utf8(&self.utf8_tail) {
                Ok(_) => self.utf8_tail.clear(),
                Err(e) if e.error_len().is_none() => {
                    self.utf8_tail.drain(..e.valid_up_to());
                }
                Err(_) => {
                    self.text = false;
                    self.utf8_tail.clear();
                }
            }
        }
        self.chunks.push(put(self.session, &self.block)?);
        self.block.clear();
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<Value, String> {
        if !self.block.is_empty() || self.chunks.is_empty() {
            self.store_block()?;
        }
        let mut meta =
            json!({"bytes":self.size,"sha256":crate::codec::lower_hex(&self.hash.finalize())});
        if self.chunks.len() > 1 {
            let index = serde_json::to_vec(&self.chunks).map_err(|e| e.to_string())?;
            if index.len() > super::OBJECT_LIMIT {
                return Err("Evidence chunk index exceeds the metadata limit".into());
            }
            meta["chunk_index_sha256"] = json!(put(self.session, &index)?);
            meta["utf8"] = json!(self.text && self.utf8_tail.is_empty());
        }
        Ok(meta)
    }
}

impl Write for Snapshot<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = bytes.len().min(CHUNK - self.block.len());
        self.block.extend_from_slice(&bytes[..count]);
        if self.block.len() == CHUNK {
            self.store_block().map_err(io::Error::other)?;
        }
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn freeze(s: &Session, mut input: impl Read) -> Result<Value, String> {
    let mut snapshot = Snapshot::new(s);
    io::copy(&mut input, &mut snapshot).map_err(|e| e.to_string())?;
    snapshot.finish()
}

pub(super) fn window(s: &Session, meta: &Value, offset: usize) -> Result<(Vec<u8>, bool), String> {
    let total = meta["bytes"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("Missing evidence size")?;
    if offset > total {
        return Err("Evidence offset exceeds object".into());
    }
    let end = offset.saturating_add(PAGE).min(total);
    if let Some(index) = meta["chunk_index_sha256"].as_str() {
        let hashes: Vec<String> =
            serde_json::from_slice(&get(s, index)?).map_err(|e| e.to_string())?;
        if hashes.len() != total.div_ceil(CHUNK) {
            return Err("Evidence chunk count changed".into());
        }
        let mut out = Vec::with_capacity(end - offset);
        let mut at = offset;
        while at < end {
            let start = at / CHUNK * CHUNK;
            let bytes = get(s, &hashes[at / CHUNK])?;
            if bytes.len() != CHUNK.min(total - start) {
                return Err("Evidence chunk size changed".into());
            }
            let until = end.min(start + bytes.len());
            out.extend_from_slice(&bytes[at - start..until - start]);
            at = until;
        }
        Ok((out, meta["utf8"].as_bool().ok_or("Missing chunk encoding")?))
    } else {
        // Previous releases stored one verified blob per grant.
        let data = get(
            s,
            meta["sha256"].as_str().ok_or("Missing content identity")?,
        )?;
        if data.len() != total {
            return Err("Evidence size changed".into());
        }
        Ok((
            data[offset..end].to_vec(),
            std::str::from_utf8(&data).is_ok(),
        ))
    }
}
