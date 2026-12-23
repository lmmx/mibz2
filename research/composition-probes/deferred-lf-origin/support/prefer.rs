#[inline]
pub(super) fn prefer(bytes: &[u8]) -> bool {
    bytes.len() >= 8192 && bytes[..256].iter().filter(|&&x| x >= 33).count() >= 128
}

#[cfg(test)]
mod checks;
