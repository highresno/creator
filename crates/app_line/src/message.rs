use serde::Serialize;
use serde::de::DeserializeOwned;
use std::io::{self, Read, Write};

const LONGEST: u32 = 256 << 20;

pub fn send(to: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let data = serde_json::to_vec(message)?;
    let length = u32::try_from(data.len()).map_err(|_| io::Error::other("too long"))?;
    let mut whole = length.to_le_bytes().to_vec();
    whole.extend(data);
    to.write_all(&whole)
}

/// Waits for the next message. An error when the other side is gone or says something that is not one.
pub fn receive<Said: DeserializeOwned>(from: &mut impl Read) -> io::Result<Said> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length);
    if length > LONGEST {
        return Err(io::Error::other("too long"));
    }
    let mut data = Vec::new();
    from.take(u64::from(length)).read_to_end(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_is_heard_and_nonsense_is_refused() {
        let mut line = Vec::new();
        send(&mut line, &["one", "two"]).unwrap();
        assert_eq!(receive::<Vec<String>>(&mut line.as_slice()).unwrap(), ["one", "two"]);
        assert!(receive::<Vec<String>>(&mut line[..line.len() - 1].as_ref()).is_err());
        // A web page that tries: its first letters are a length nobody sends.
        assert!(receive::<Vec<String>>(&mut b"POST / HTTP/1.1\r\n".as_slice()).is_err());
    }
}
