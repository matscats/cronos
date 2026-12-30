use std::str;

use super::WalError;
use super::record::Record;

#[derive(Debug)]
pub(super) struct WalContent {
    payloads: Vec<String>,
    size: usize,
}

impl WalContent {
    pub(super) fn decode(bytes: &[u8]) -> Result<Self, WalError> {
        let lines = Self::complete_lines(bytes);

        let payloads = lines
            .split_inclusive(|byte| *byte == b'\n')
            .enumerate()
            .map(|(index, line)| {
                str::from_utf8(line)
                    .ok()
                    .and_then(Record::decode)
                    .map(|record| record.payload().to_string())
                    .ok_or(WalError::Corrupted { line: index + 1 })
            })
            .collect::<Result<_, _>>()?;

        Ok(Self {
            payloads,
            size: lines.len(),
        })
    }

    pub(super) fn size(&self) -> usize {
        self.size
    }

    pub(super) fn into_payloads(self) -> Vec<String> {
        self.payloads
    }

    fn complete_lines(bytes: &[u8]) -> &[u8] {
        let end = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |position| position + 1);

        &bytes[..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAYLOADS: [&str; 3] = ["first", "second record", "third"];

    fn encode(payloads: &[&str]) -> Vec<u8> {
        payloads
            .iter()
            .map(|payload| Record::new(payload).encode())
            .collect::<String>()
            .into_bytes()
    }

    #[test]
    fn a_cut_at_any_byte_keeps_the_complete_records() {
        let content = encode(&PAYLOADS);

        for cut in 0..=content.len() {
            let content = &content[..cut];
            let complete = content.iter().filter(|byte| **byte == b'\n').count();
            let decoded = WalContent::decode(content).unwrap();

            assert_eq!(decoded.size(), encode(&PAYLOADS[..complete]).len());
            assert_eq!(
                decoded.into_payloads(),
                PAYLOADS[..complete],
                "cut at byte {cut}"
            );
        }
    }

    #[test]
    fn a_changed_bit_before_the_last_record_is_corruption() {
        let content = encode(&PAYLOADS);
        let last_record = encode(&PAYLOADS[..2]).len();

        for position in 0..last_record {
            for bit in 0..8 {
                let mut changed = content.clone();
                changed[position] ^= 1 << bit;
                assert!(
                    WalContent::decode(&changed).is_err(),
                    "bit {bit} of byte {position}"
                );
            }
        }
    }
}
