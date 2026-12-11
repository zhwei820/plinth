//! 加密文件：文件名以 [`SUFFIX`]（`.c.md`）结尾的 Markdown 加密存放。
//!
//! 格式与 Yank Note 相同，两边可以互相打开，不能改：密钥是密码的 MD5（小写十六进制）前 16 个字符
//! 的 UTF-8 字节，IV 与密钥相同，AES-128-CBC 加 PKCS#7 填充；文件内容是密文的 base64（标准字母表，
//! 带填充），没有文件头、盐和版本号。同一密码加密同一内容总得到同一密文，密码只经过一次 MD5：
//! 只能防随手翻看，挡不住针对性的暴力破解。

use aes::Aes128;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use base64ct::{Base64, Encoding as _};
use md5::{Digest, Md5};
use std::path::Path;

/// 加密文件的文件名后缀。
pub const SUFFIX: &str = ".c.md";

const BLOCK: usize = 16;

/// 文件 `path` 是否按加密文件读写：文件名以 [`SUFFIX`] 结尾（区分大小写，与 Yank Note 相同）。
pub fn is_encrypted(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(SUFFIX))
}

/// 由密码得到的密钥；只留在内存里，不写入磁盘、现场或备份。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key([u8; BLOCK]);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(..)")
    }
}

impl Key {
    /// 由密码得到密钥；密码为空时返回 `None`。
    pub fn from_password(password: &str) -> Option<Key> {
        if password.is_empty() {
            return None;
        }
        let digest = Md5::digest(password.as_bytes());
        let mut key = [0u8; BLOCK];
        for (i, byte) in digest.iter().take(BLOCK / 2).enumerate() {
            key[i * 2] = HEX[usize::from(byte >> 4)];
            key[i * 2 + 1] = HEX[usize::from(byte & 0x0f)];
        }
        Some(Key(key))
    }

    fn cipher(&self) -> Aes128 {
        Aes128::new(GenericArray::from_slice(&self.0))
    }
}

const HEX: &[u8; 16] = b"0123456789abcdef";

/// 把 `text` 加密成文件内容（base64）。
pub fn encrypt(text: &str, key: Key) -> String {
    let cipher = key.cipher();
    let bytes = text.as_bytes();
    let pad = BLOCK - bytes.len() % BLOCK;
    let mut data = Vec::with_capacity(bytes.len() + pad);
    data.extend_from_slice(bytes);
    data.resize(bytes.len() + pad, pad as u8);
    let mut prev = key.0;
    for block in data.as_chunks_mut::<BLOCK>().0 {
        for (b, p) in block.iter_mut().zip(prev) {
            *b ^= p;
        }
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
        prev = *block;
    }
    Base64::encode_string(&data)
}

/// 解密失败：密码不对，或内容不是加密文件。两者无法区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undecryptable;

/// 解密文件内容 `data`（base64，前后的空白忽略）。
///
/// # Errors
///
/// 不是 base64、长度不是整块、填充不对或解出的不是 UTF-8 时返回 [`Undecryptable`]：密码错时
/// 几乎总落在其中一种。
pub fn decrypt(data: &[u8], key: Key) -> Result<String, Undecryptable> {
    let data = std::str::from_utf8(data.trim_ascii()).map_err(|_| Undecryptable)?;
    let mut bytes = Base64::decode_vec(data).map_err(|_| Undecryptable)?;
    if bytes.is_empty() || bytes.len() % BLOCK != 0 {
        return Err(Undecryptable);
    }
    let cipher = key.cipher();
    let mut prev = key.0;
    for block in bytes.as_chunks_mut::<BLOCK>().0 {
        let next = *block;
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
        for (b, p) in block.iter_mut().zip(prev) {
            *b ^= p;
        }
        prev = next;
    }
    let pad = usize::from(*bytes.last().ok_or(Undecryptable)?);
    if pad == 0
        || pad > BLOCK
        || !bytes[bytes.len() - pad..]
            .iter()
            .all(|&b| usize::from(b) == pad)
    {
        return Err(Undecryptable);
    }
    bytes.truncate(bytes.len() - pad);
    String::from_utf8(bytes).map_err(|_| Undecryptable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_suffix() {
        assert!(is_encrypted(Path::new("/a/note.c.md")));
        assert!(!is_encrypted(Path::new("/a/note.md")));
        assert!(!is_encrypted(Path::new("/a/note.C.md")));
        assert!(!is_encrypted(Path::new("/a.c.md/note.md")));
    }

    #[test]
    fn key_is_md5_hex_prefix() {
        // MD5("123") = 202cb962ac59075b964b07152d234b70
        let key = Key::from_password("123").unwrap();
        assert_eq!(&key.0, b"202cb962ac59075b");
        assert!(Key::from_password("").is_none());
    }

    /// 期望值由 Node.js 的 `aes-128-cbc` 按同样的密钥和 IV 算出，与 Yank Note 写出的相同。
    #[test]
    fn matches_yank_note_output() {
        let key = Key::from_password("123").unwrap();
        assert_eq!(encrypt("hello", key), "n64o5K2FWwSwBxC6KNcQKg==");
        let key = Key::from_password("密码").unwrap();
        assert_eq!(encrypt("# 标题\n", key), "4GQ886Nq6kPqhjp1aB9T8g==");
        assert_eq!(
            decrypt(b"4GQ886Nq6kPqhjp1aB9T8g==\n", key).unwrap(),
            "# 标题\n"
        );
    }

    #[test]
    fn round_trips_and_rejects_wrong_password() {
        let key = Key::from_password("密码").unwrap();
        for text in [
            "",
            "# 标题\n\n正文\r\n",
            &"x".repeat(16),
            &"长".repeat(1000),
        ] {
            let cipher = encrypt(text, key);
            assert_eq!(
                decrypt(format!("\n{cipher}\n").as_bytes(), key).unwrap(),
                text
            );
        }
        let cipher = encrypt("# secret\n", key);
        let wrong = Key::from_password("other").unwrap();
        assert_eq!(decrypt(cipher.as_bytes(), wrong), Err(Undecryptable));
        assert_eq!(decrypt(b"# plain markdown\n", key), Err(Undecryptable));
    }
}
