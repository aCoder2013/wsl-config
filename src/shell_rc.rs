use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

const BLOCK_BEGIN: &str = "# >>> wsl-config: proxy.env (managed)";
const BLOCK_END: &str = "# <<< wsl-config: proxy.env (managed)";

pub fn ensure_init(rc_path: &PathBuf, source_line: &str) -> Result<bool> {
    let content = if rc_path.exists() {
        fs::read_to_string(rc_path).with_context(|| format!("read {}", rc_path.display()))?
    } else {
        String::new()
    };

    if content.contains(BLOCK_BEGIN) {
        return Ok(false);
    }

    let mut block = String::new();
    if !content.is_empty() && !content.ends_with('\n') {
        block.push('\n');
    }
    block.push_str(BLOCK_BEGIN);
    block.push('\n');
    block.push_str(source_line);
    block.push('\n');
    block.push_str(BLOCK_END);
    block.push('\n');

    let new_content = content + &block;
    if let Some(parent) = rc_path.parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(rc_path, new_content).with_context(|| format!("write {}", rc_path.display()))?;
    Ok(true)
}

pub fn remove_block(rc_path: &PathBuf) -> Result<bool> {
    if !rc_path.exists() {
        return Ok(false);
    }
    let content = fs::read_to_string(rc_path).with_context(|| format!("read {}", rc_path.display()))?;
    let Some(start) = content.find(BLOCK_BEGIN) else {
        return Ok(false);
    };
    let tail = &content[start..];
    let Some(end_rel) = tail.find(BLOCK_END) else {
        anyhow::bail!("malformed wsl-config block in {}: missing end marker", rc_path.display());
    };
    let end = start + end_rel + BLOCK_END.len();
    let before = content[..start].trim_end_matches(['\n', '\r']);
    let after = content[end..].trim_start_matches(['\n', '\r']);
    let new_content = if before.is_empty() {
        after.to_string()
    } else if after.is_empty() {
        format!("{before}\n")
    } else {
        format!("{before}\n\n{after}\n")
    };
    fs::write(rc_path, new_content).with_context(|| format!("write {}", rc_path.display()))?;
    Ok(true)
}
