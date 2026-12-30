#[derive(Debug, PartialEq, Eq)]
pub(super) struct Record<'a> {
    payload: &'a str,
}

impl<'a> Record<'a> {
    pub(super) fn new(payload: &'a str) -> Self {
        assert!(!payload.contains('\n'), "a record must be a single line");
        Self { payload }
    }

    pub(super) fn decode(line: &'a str) -> Option<Self> {
        let line = line.strip_suffix('\n')?;
        let (expected, payload) = line.split_once(' ')?;

        (checksum(payload) == expected).then_some(Self { payload })
    }

    pub(super) fn encode(&self) -> String {
        format!("{} {}\n", checksum(self.payload), self.payload)
    }

    pub(super) fn payload(&self) -> &'a str {
        self.payload
    }
}

fn checksum(payload: &str) -> String {
    format!("{:08x}", crc32fast::hash(payload.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_what_it_encodes() {
        for payload in ["", "hello", "two words", "ação"] {
            let record = Record::new(payload);
            assert_eq!(Record::decode(&record.encode()), Some(record));
        }
    }

    #[test]
    fn uses_the_documented_format() {
        assert_eq!(Record::new("123456789").encode(), "cbf43926 123456789\n");
    }

    #[test]
    fn rejects_invalid_lines() {
        for line in [
            "",
            "\n",
            "cbf43926\n",
            "cbf43926 12345678\n",
            "cbf43926 123456789",
        ] {
            assert_eq!(Record::decode(line), None, "unexpected result for '{line}'");
        }
    }
}
