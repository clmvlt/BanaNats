//! Octets en hexadécimal.

const PER_LINE: usize = 16;

pub fn compact(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn parse(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text.chars().map(|c| c.to_digit(16).map(|digit| digit as u8)).collect();
    let digits = digits.filter(|digits| digits.len().is_multiple_of(2))?;
    Some(digits.chunks(2).map(|pair| pair[0] << 4 | pair[1]).collect())
}

/// Position, seize octets, puis leurs caractères affichables.
pub fn dump(bytes: &[u8]) -> String {
    let lines = bytes.chunks(PER_LINE).enumerate().map(|(i, line)| {
        let cells: Vec<String> = line.iter().map(|byte| format!("{byte:02x}")).collect();
        let (left, right) = cells.split_at(cells.len().min(PER_LINE / 2));
        let printable = |byte: &u8| if (0x20..0x7f).contains(byte) { char::from(*byte) } else { '.' };
        let text: String = line.iter().map(printable).collect();
        format!("{:08x}  {:<23}  {:<23}  {text}", i * PER_LINE, left.join(" "), right.join(" "))
    });
    lines.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_aligns_short_lines() {
        let dump = dump(b"bananats, 17 oct\x00");
        let lines: Vec<&str> = dump.lines().collect();
        assert_eq!(lines[0], "00000000  62 61 6e 61 6e 61 74 73  2c 20 31 37 20 6f 63 74  bananats, 17 oct");
        assert_eq!(lines[1].rfind('.'), lines[0].rfind("bananats"));
    }

    #[test]
    fn parses_what_it_prints() {
        assert_eq!(parse(&compact(&[0, 127, 255])).unwrap(), [0, 127, 255]);
        assert!(parse("abc").is_none() && parse("zz").is_none());
    }
}
