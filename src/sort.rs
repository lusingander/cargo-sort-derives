use std::{
    collections::{HashMap, HashSet},
    io::BufRead,
    path::Path,
    sync::LazyLock,
};

use regex::{NoExpand, Regex};

use crate::ext::BufReadExt;

const DERIVE_PATTERN: &str = r"#\[derive\(\s*([^\)]+?)\s*\)\]";
const CFG_ATTR_PATTERN: &str = r"#\[cfg_attr\((.+),\s*derive\(\s*([^\)]+?)\s*\)\)\]";

static DERIVE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(DERIVE_PATTERN).unwrap());
static CFG_ATTR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(CFG_ATTR_PATTERN).unwrap());

static MULTILINE_DERIVE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)#\[derive\(([^\)]+)\)\]").unwrap());
static MULTILINE_CFG_ATTR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)#\[cfg_attr\((.+?),\s*derive\(([^\)]+)\),?\s*\)\]").unwrap());

fn is_multiline_attr_start(line: &str) -> bool {
    let trimmed = line.trim_start();
    (trimmed.starts_with("#[derive(") || trimmed.starts_with("#[cfg_attr("))
        && !trimmed.contains(")]")
}

fn find_attr_end(lines: &[String], start: usize) -> Option<usize> {
    let mut paren_depth: i32 = 0;
    let mut saw_open = false;
    for (idx, line) in lines.iter().enumerate().skip(start) {
        for ch in line.chars() {
            match ch {
                '(' => {
                    paren_depth += 1;
                    saw_open = true;
                }
                ')' => {
                    paren_depth -= 1;
                    if saw_open && paren_depth == 0 {
                        return Some(idx);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn sort_multiline_block(
    block: &str,
    order_map: &HashMap<String, usize>,
    preserve: bool,
    qualified_last: bool,
) -> Option<String> {
    // Avoid corrupting attributes that contain comments.
    if block.contains("//") || block.contains("/*") {
        return None;
    }

    let derives_match = if let Some(caps) = MULTILINE_DERIVE_RE.captures(block) {
        caps.get(1)
    } else if let Some(caps) = MULTILINE_CFG_ATTR_RE.captures(block) {
        caps.get(2)
    } else {
        None
    }?;

    let inner = derives_match.as_str();
    let mut spans: Vec<(usize, usize, DeriveTrait)> = Vec::new();
    let mut offset = 0;
    for part in inner.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            let leading_ws = part.len() - part.trim_start().len();
            let start = derives_match.start() + offset + leading_ws;
            let end = start + trimmed.len();
            let base_name = trimmed.split(':').next_back().unwrap_or(trimmed).trim();
            spans.push((
                start,
                end,
                DeriveTrait {
                    s: trimmed.into(),
                    base_name: base_name.into(),
                },
            ));
        }
        offset += part.len() + 1;
    }

    if spans.len() <= 1 {
        return None;
    }

    let derives: Vec<DeriveTrait> = spans.iter().map(|(_, _, d)| d.clone()).collect();
    let sorted = sort_derive_traits(&derives, order_map, preserve, qualified_last);
    if sorted == derives {
        return None;
    }

    let mut out = String::with_capacity(block.len());
    let mut cursor = 0;
    for ((start, end, _), replacement) in spans.iter().zip(sorted.iter()) {
        out.push_str(&block[cursor..*start]);
        out.push_str(&replacement.s);
        cursor = *end;
    }
    out.push_str(&block[cursor..]);
    Some(out)
}

const DISABLE_NEXT_LINE: &str = "sort-derives-disable-next-line";
const DISABLE_START: &str = "sort-derives-disable-start";
const DISABLE_END: &str = "sort-derives-disable-end";

const IGNORE: usize = usize::MAX / 2;

pub fn sort(
    file_path: &Path,
    line_numbers: HashSet<usize>,
    order_map: &HashMap<String, usize>,
    preserve: bool,
    qualified_last: bool,
) -> Result<(Vec<String>, Vec<String>), std::io::Error> {
    let file = std::fs::File::open(file_path)?;
    let reader = std::io::BufReader::new(file);
    sort_reader(
        reader,
        Some(&line_numbers),
        order_map,
        preserve,
        qualified_last,
    )
}

pub fn sort_stdin(
    input: &str,
    order_map: &HashMap<String, usize>,
    preserve: bool,
    qualified_last: bool,
) -> Result<(Vec<String>, Vec<String>), std::io::Error> {
    let reader = std::io::Cursor::new(input);
    sort_reader(reader, None, order_map, preserve, qualified_last)
}

fn sort_reader<R: BufRead>(
    reader: R,
    line_numbers: Option<&HashSet<usize>>,
    order_map: &HashMap<String, usize>,
    preserve: bool,
    qualified_last: bool,
) -> Result<(Vec<String>, Vec<String>), std::io::Error> {
    let capacity = line_numbers.map_or(0, HashSet::len);
    let mut old_lines = Vec::with_capacity(capacity);
    let mut new_lines = Vec::with_capacity(capacity);

    let mut disable_next_line = false;
    let mut disable_range = false;

    let lines: Vec<String> = reader
        .lines_with_terminator()
        .collect::<Result<Vec<_>, _>>()?;

    let mut i = 0;
    while i < lines.len() {
        let n = i + 1;
        let line = &lines[i];
        let should_sort = line_numbers.is_none_or(|line_numbers| line_numbers.contains(&n));

        if !disable_next_line && !disable_range && should_sort {
            if let Some(derives) = parse_derive_traits(line) {
                let sorted_derives =
                    sort_derive_traits(&derives, order_map, preserve, qualified_last);
                let new_line = replace_line(line, &sorted_derives);
                old_lines.push(line.clone());
                new_lines.push(new_line);
                disable_next_line = false;
                i += 1;
                continue;
            }

            if is_multiline_attr_start(line)
                && let Some(end_idx) = find_attr_end(&lines, i)
            {
                let block = lines[i..=end_idx].concat();
                if let Some(sorted_block) =
                    sort_multiline_block(&block, order_map, preserve, qualified_last)
                {
                    let sorted_block_lines: Vec<String> = std::io::Cursor::new(sorted_block)
                        .lines_with_terminator()
                        .collect::<Result<Vec<_>, _>>()?;
                    old_lines.extend_from_slice(&lines[i..=end_idx]);
                    new_lines.extend(sorted_block_lines);
                    disable_next_line = false;
                    i = end_idx + 1;
                    continue;
                }
            }
        }

        disable_next_line = false;
        if line.contains(DISABLE_NEXT_LINE) {
            disable_next_line = true;
        }

        if line.contains(DISABLE_START) {
            disable_range = true;
        }
        if line.contains(DISABLE_END) {
            disable_range = false;
        }

        old_lines.push(line.clone());
        new_lines.push(line.clone());
        i += 1;
    }

    Ok((old_lines, new_lines))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeriveTrait {
    pub s: String,
    pub base_name: String,
}

pub(crate) fn parse_derive_traits(line: &str) -> Option<Vec<DeriveTrait>> {
    let derives_str = if let Some(caps) = DERIVE_RE.captures(line) {
        caps.get(1).map(|m| m.as_str())
    } else if let Some(caps) = CFG_ATTR_RE.captures(line) {
        caps.get(2).map(|m| m.as_str())
    } else {
        None
    };

    derives_str.map(|s| {
        s.split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| {
                let base_name = s.split(':').next_back().unwrap_or(s).trim();
                DeriveTrait {
                    s: s.into(),
                    base_name: base_name.into(),
                }
            })
            .collect()
    })
}

pub fn build_order_map(custom_order: Option<&Vec<String>>) -> HashMap<String, usize> {
    match custom_order {
        Some(custom_order) => {
            let head_order = custom_order
                .iter()
                .take_while(|s| *s != "...")
                .enumerate()
                .map(|(i, s)| (s.clone(), i));
            let tail_order = custom_order
                .iter()
                .skip_while(|s| *s != "...")
                .skip(1)
                .enumerate()
                .map(|(i, s)| (s.clone(), i + IGNORE + 1));
            head_order.chain(tail_order).collect()
        }
        None => HashMap::new(),
    }
}

fn sort_derive_traits(
    derives: &[DeriveTrait],
    order_map: &HashMap<String, usize>,
    preserve: bool,
    qualified_last: bool,
) -> Vec<DeriveTrait> {
    let mut sorted_derives = derives.to_vec();
    sorted_derives.sort_by(|a, b| {
        if qualified_last {
            let qualification = a.s.contains("::").cmp(&b.s.contains("::"));
            if !qualification.is_eq() {
                return qualification;
            }
        }

        let priority_a = order_map.get(&a.base_name).copied().unwrap_or(IGNORE);
        let priority_b = order_map.get(&b.base_name).copied().unwrap_or(IGNORE);

        if preserve && priority_a == IGNORE && priority_b == IGNORE {
            std::cmp::Ordering::Equal
        } else {
            priority_a
                .cmp(&priority_b)
                .then_with(|| a.base_name.cmp(&b.base_name))
                .then_with(|| a.s.cmp(&b.s))
        }
    });

    sorted_derives
}

fn replace_line(line: &str, sorted_derives: &[DeriveTrait]) -> String {
    let sorted_derive_str = sorted_derives
        .iter()
        .map(|d| d.s.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    if let Some(_caps) = DERIVE_RE.captures(line) {
        let replacement = format!("#[derive({sorted_derive_str})]");
        return DERIVE_RE.replace(line, NoExpand(&replacement)).into();
    }

    if let Some(caps) = CFG_ATTR_RE.captures(line) {
        let condition = caps.get(1).unwrap().as_str();
        let replacement = format!("#[cfg_attr({condition}, derive({sorted_derive_str}))]");
        return CFG_ATTR_RE.replace(line, NoExpand(&replacement)).into();
    }

    line.to_string()
}

// sort-derives-disable-start
#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn test_parse_derive_traits() {
        let line = "#[derive(Debug, cmp::Eq, Foo, std::clone::Clone, Hash, cmp::PartialOrd, foo::bar::Bar)]";
        let actual = parse_derive_traits(line).unwrap();
        let expected = vec![
            dt("Debug", "Debug"),
            dt("cmp::Eq", "Eq"),
            dt("Foo", "Foo"),
            dt("std::clone::Clone", "Clone"),
            dt("Hash", "Hash"),
            dt("cmp::PartialOrd", "PartialOrd"),
            dt("foo::bar::Bar", "Bar"),
        ];
        assert_eq!(actual, expected);
    }

    #[rstest]
    #[case::spaces_on_both_sides("serde :: Serialize")]
    #[case::space_after_separator("serde:: Serialize")]
    #[case::space_before_separator("serde ::Serialize")]
    #[case::tab_after_separator("serde::\tSerialize")]
    #[case::absolute_path("::serde :: Serialize")]
    #[case::nested_path("foo :: bar :: Serialize")]
    fn test_parse_derive_traits_with_whitespace_in_paths(
        #[case] path: &str,
        #[values(false, true)] cfg_attr: bool,
    ) {
        let line = if cfg_attr {
            format!("#[cfg_attr(feature = \"serde\", derive(Debug, {path}))]")
        } else {
            format!("#[derive(Debug, {path})]")
        };
        let actual = parse_derive_traits(&line).unwrap();
        let expected = vec![dt("Debug", "Debug"), dt(path, "Serialize")];
        assert_eq!(actual, expected, "{line}");
    }

    #[test]
    fn test_parse_derive_traits_with_cfg_attr() {
        let line = "#[cfg_attr(feature = \"serde\", derive(Serialize, Deserialize))]";
        let actual = parse_derive_traits(line).unwrap();
        let expected = vec![
            dt("Serialize", "Serialize"),
            dt("Deserialize", "Deserialize"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parse_derive_traits_with_complex_cfg_attr() {
        let line = "#[cfg_attr(all(feature = \"serde\", not(test)), derive(serde::Serialize, serde::Deserialize, Debug))]";
        let actual = parse_derive_traits(line).unwrap();
        let expected = vec![
            dt("serde::Serialize", "Serialize"),
            dt("serde::Deserialize", "Deserialize"),
            dt("Debug", "Debug"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_derive_traits_without_order() {
        let derives = vec![
            dt("Debug", "Debug"),
            dt("b::Eq", "Eq"),
            dt("a::Eq", "Eq"),
            dt("cmp::Eq", "Eq"),
            dt("Eq", "Eq"),
            dt("b::Foo", "Foo"),
            dt("a::Foo", "Foo"),
            dt("Foo", "Foo"),
            dt("std::clone::Clone", "Clone"),
            dt("Hash", "Hash"),
            dt("cmp::PartialOrd", "PartialOrd"),
            dt("foo::bar::Bar", "Bar"),
        ];
        let order = None;
        let order_map = build_order_map(order.as_ref());
        let actual = sort_derive_traits(&derives, &order_map, false, false);
        let expected = vec![
            dt("foo::bar::Bar", "Bar"),
            dt("std::clone::Clone", "Clone"),
            dt("Debug", "Debug"),
            dt("Eq", "Eq"),
            dt("a::Eq", "Eq"),
            dt("b::Eq", "Eq"),
            dt("cmp::Eq", "Eq"),
            dt("Foo", "Foo"),
            dt("a::Foo", "Foo"),
            dt("b::Foo", "Foo"),
            dt("Hash", "Hash"),
            dt("cmp::PartialOrd", "PartialOrd"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_derive_traits_with_order() {
        let derives = vec![
            dt("Debug", "Debug"),
            dt("b::Eq", "Eq"),
            dt("a::Eq", "Eq"),
            dt("cmp::Eq", "Eq"),
            dt("Eq", "Eq"),
            dt("b::Foo", "Foo"),
            dt("a::Foo", "Foo"),
            dt("Foo", "Foo"),
            dt("std::clone::Clone", "Clone"),
            dt("Hash", "Hash"),
            dt("cmp::PartialOrd", "PartialOrd"),
            dt("foo::bar::Bar", "Bar"),
        ];
        let order = Some(
            vec![
                "Debug",
                "Default",
                "Clone",
                "Copy",
                "PartialEq",
                "Eq",
                "PartialOrd",
                "Ord",
                "Hash",
            ]
            .into_iter()
            .map(Into::into)
            .collect(),
        );
        let order_map = build_order_map(order.as_ref());
        let actual = sort_derive_traits(&derives, &order_map, false, false);
        let expected = vec![
            dt("Debug", "Debug"),
            dt("std::clone::Clone", "Clone"),
            dt("Eq", "Eq"),
            dt("a::Eq", "Eq"),
            dt("b::Eq", "Eq"),
            dt("cmp::Eq", "Eq"),
            dt("cmp::PartialOrd", "PartialOrd"),
            dt("Hash", "Hash"),
            dt("foo::bar::Bar", "Bar"),
            dt("Foo", "Foo"),
            dt("a::Foo", "Foo"),
            dt("b::Foo", "Foo"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_derive_traits_with_order_and_preserve() {
        let derives = vec![
            dt("Debug", "Debug"),
            dt("b::Eq", "Eq"),
            dt("a::Eq", "Eq"),
            dt("cmp::Eq", "Eq"),
            dt("Eq", "Eq"),
            dt("b::Foo", "Foo"),
            dt("a::Foo", "Foo"),
            dt("Foo", "Foo"),
            dt("std::clone::Clone", "Clone"),
            dt("Hash", "Hash"),
            dt("cmp::PartialOrd", "PartialOrd"),
            dt("foo::bar::Bar", "Bar"),
        ];
        let order = Some(
            vec![
                "Debug",
                "Default",
                "Clone",
                "Copy",
                "PartialEq",
                "Eq",
                "PartialOrd",
                "Ord",
                "Hash",
            ]
            .into_iter()
            .map(Into::into)
            .collect(),
        );
        let order_map = build_order_map(order.as_ref());
        let actual = sort_derive_traits(&derives, &order_map, true, false);
        let expected = vec![
            dt("Debug", "Debug"),
            dt("std::clone::Clone", "Clone"),
            dt("Eq", "Eq"),
            dt("a::Eq", "Eq"),
            dt("b::Eq", "Eq"),
            dt("cmp::Eq", "Eq"),
            dt("cmp::PartialOrd", "PartialOrd"),
            dt("Hash", "Hash"),
            dt("b::Foo", "Foo"),
            dt("a::Foo", "Foo"),
            dt("Foo", "Foo"),
            dt("foo::bar::Bar", "Bar"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_derive_traits_with_head_ellipsis_order() {
        let derives = vec![
            dt("D", "D"),
            dt("B", "B"),
            dt("A", "A"),
            dt("E", "E"),
            dt("F", "F"),
            dt("C", "C"),
            dt("G", "G"),
        ];
        let order = Some(vec!["...", "D", "A"].into_iter().map(Into::into).collect());
        let order_map = build_order_map(order.as_ref());
        let actual = sort_derive_traits(&derives, &order_map, false, false);
        let expected = vec![
            // ellipsis
            dt("B", "B"),
            dt("C", "C"),
            dt("E", "E"),
            dt("F", "F"),
            dt("G", "G"),
            // tail
            dt("D", "D"),
            dt("A", "A"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_derive_traits_with_middle_ellipsis_order() {
        let derives = vec![
            dt("x::D", "D"),
            dt("x::B", "B"),
            dt("A", "A"),
            dt("E", "E"),
            dt("x::F", "F"),
            dt("C", "C"),
            dt("G", "G"),
        ];
        let order = Some(
            vec!["B", "G", "...", "D", "A"]
                .into_iter()
                .map(Into::into)
                .collect(),
        );
        let order_map = build_order_map(order.as_ref());
        let actual = sort_derive_traits(&derives, &order_map, false, false);
        let expected = vec![
            // head
            dt("x::B", "B"),
            dt("G", "G"),
            // ellipsis
            dt("C", "C"),
            dt("E", "E"),
            dt("x::F", "F"),
            // tail
            dt("x::D", "D"),
            dt("A", "A"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_derive_traits_with_tail_ellipsis_order() {
        let derives = vec![
            dt("D", "D"),
            dt("B", "B"),
            dt("A", "A"),
            dt("E", "E"),
            dt("F", "F"),
            dt("C", "C"),
            dt("G", "G"),
        ];
        let order = Some(vec!["B", "G", "..."].into_iter().map(Into::into).collect());
        let order_map = build_order_map(order.as_ref());
        let actual = sort_derive_traits(&derives, &order_map, false, false);
        let expected = vec![
            // head
            dt("B", "B"),
            dt("G", "G"),
            // ellipsis
            dt("A", "A"),
            dt("C", "C"),
            dt("D", "D"),
            dt("E", "E"),
            dt("F", "F"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_derive_traits_with_middle_ellipsis_order_and_preserve() {
        let derives = vec![
            dt("x::D", "D"),
            dt("x::B", "B"),
            dt("A", "A"),
            dt("E", "E"),
            dt("x::F", "F"),
            dt("C", "C"),
            dt("G", "G"),
        ];
        let order = Some(
            vec!["B", "G", "...", "D", "A"]
                .into_iter()
                .map(Into::into)
                .collect(),
        );
        let order_map = build_order_map(order.as_ref());
        let actual = sort_derive_traits(&derives, &order_map, true, false);
        let expected = vec![
            // head
            dt("x::B", "B"),
            dt("G", "G"),
            // ellipsis
            dt("E", "E"),
            dt("x::F", "F"),
            dt("C", "C"),
            // tail
            dt("x::D", "D"),
            dt("A", "A"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_sort_stdin_preserves_original_order_without_custom_order() {
        let input = "#[derive(z::Z, B, a::A, C)]\n";

        let (_, new_lines) = sort_stdin(input, &build_order_map(None), true, false).unwrap();

        assert_eq!(new_lines.concat(), input);
    }

    #[test]
    fn test_sort_stdin_qualified_last() {
        let input = "#[derive(Clone, Copy, Debug, derive_more::Deref, Eq, PartialEq)]\n";
        let expected = "#[derive(Clone, Copy, Debug, Eq, PartialEq, derive_more::Deref)]\n";

        let (_, new_lines) = sort_stdin(input, &build_order_map(None), false, true).unwrap();

        assert_eq!(new_lines.concat(), expected);
    }

    #[rstest]
    #[case::unsorted(false)]
    #[case::already_sorted(true)]
    fn test_qualified_last_sorts_each_group_by_name(#[case] already_sorted: bool) {
        assert_qualified_last(
            "z::Alpha, Debug, b::Eq, Clone, a::Eq, Eq",
            "Clone, Debug, Eq, z::Alpha, a::Eq, b::Eq",
            None,
            false,
            already_sorted,
        );
    }

    #[rstest]
    #[case::unsorted(false)]
    #[case::already_sorted(true)]
    fn test_qualified_last_takes_precedence_over_order(#[case] already_sorted: bool) {
        assert_qualified_last(
            "serde::Deserialize, Hash, Deserialize, Clone, serde::Serialize, Serialize",
            "Serialize, Deserialize, Clone, Hash, serde::Serialize, serde::Deserialize",
            Some("Serialize, Deserialize"),
            false,
            already_sorted,
        );
    }

    #[rstest]
    #[case::head("..., Z, A", "B, C, Z, A, x::B, x::C, x::Z, x::A")]
    #[case::middle("C, ..., Z, A", "C, B, Z, A, x::C, x::B, x::Z, x::A")]
    #[case::tail("C, Z, ...", "C, Z, A, B, x::C, x::Z, x::A, x::B")]
    fn test_qualified_last_applies_ellipsis_within_each_group(
        #[case] order: &str,
        #[case] expected: &str,
        #[values(false, true)] already_sorted: bool,
    ) {
        let input = "x::Z, Z, x::C, C, x::A, A, x::B, B";
        assert_qualified_last(input, expected, Some(order), false, already_sorted);
    }

    #[rstest]
    #[case::no_order(None, "Z, C, A, B, x::Z, x::C, x::A, x::B")]
    #[case::custom_order(Some("C"), "C, Z, A, B, x::C, x::Z, x::A, x::B")]
    #[case::ellipsis(Some("C, ..., A"), "C, Z, B, A, x::C, x::Z, x::B, x::A")]
    fn test_qualified_last_preserves_unspecified_order_within_each_group(
        #[case] order: Option<&str>,
        #[case] expected: &str,
        #[values(false, true)] already_sorted: bool,
    ) {
        let input = "x::Z, Z, x::C, C, x::A, A, x::B, B";
        assert_qualified_last(input, expected, order, true, already_sorted);
    }

    #[rstest]
    #[case::qualified("serde::Serialize")]
    #[case::absolute("::serde::Serialize")]
    #[case::whitespace("serde :: Serialize")]
    #[case::crate_relative("crate::Serialize")]
    #[case::self_relative("self::Serialize")]
    #[case::super_relative("super::Serialize")]
    #[case::dollar_crate("$crate::Serialize")]
    #[case::nested("foo::bar::Serialize")]
    fn test_qualified_last_recognizes_path_forms(
        #[case] path: &str,
        #[values(false, true)] already_sorted: bool,
    ) {
        assert_qualified_last(
            &format!("{path}, Z"),
            &format!("Z, {path}"),
            None,
            false,
            already_sorted,
        );
    }

    #[rstest]
    #[case::unsorted(false)]
    #[case::already_sorted(true)]
    fn test_sort_stdin_preserves_dollar_crate_in_derive(#[case] already_sorted: bool) {
        let input = "#[derive($crate::__reexports::serde::Deserialize, Debug, $crate::__reexports::candid::CandidType)]\n";
        let expected = "#[derive($crate::__reexports::candid::CandidType, Debug, $crate::__reexports::serde::Deserialize)]\n";

        let source = if already_sorted { expected } else { input };
        let (_, new_lines) = sort_stdin(source, &build_order_map(None), false, false).unwrap();
        assert_eq!(new_lines.concat(), expected);
    }

    #[rstest]
    #[case::unsorted(false)]
    #[case::already_sorted(true)]
    fn test_sort_stdin_preserves_dollar_crate_in_cfg_attr(#[case] already_sorted: bool) {
        let input = "#[cfg_attr(feature = \"wire\", derive($crate::__reexports::serde::Serialize, Debug, $crate::__reexports::serde::Deserialize))]\n";
        let expected = "#[cfg_attr(feature = \"wire\", derive(Debug, $crate::__reexports::serde::Deserialize, $crate::__reexports::serde::Serialize))]\n";

        let source = if already_sorted { expected } else { input };
        let (_, new_lines) = sort_stdin(source, &build_order_map(None), false, false).unwrap();
        assert_eq!(new_lines.concat(), expected);
    }

    #[test]
    fn test_sort_stdin_preserves_single_dollar_crate_in_cfg_attr() {
        let single_derive =
            "#[cfg_attr(feature = \"wire\", derive($crate::__reexports::serde::Serialize))]\n";
        let (_, new_lines) =
            sort_stdin(single_derive, &build_order_map(None), false, false).unwrap();
        assert_eq!(new_lines.concat(), single_derive);
    }

    #[test]
    fn test_replace_line_with_cfg_attr() {
        let line = "#[cfg_attr(feature = \"serde\", derive(Serialize, Deserialize))]";
        let sorted_derives = vec![
            dt("Deserialize", "Deserialize"),
            dt("Serialize", "Serialize"),
        ];
        let actual = replace_line(line, &sorted_derives);
        let expected = "#[cfg_attr(feature = \"serde\", derive(Deserialize, Serialize))]";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_replace_line_with_complex_cfg_attr() {
        let line = "#[cfg_attr(all(feature = \"serde\", not(test)), derive(serde::Serialize, serde::Deserialize, Debug))]";
        let sorted_derives = vec![
            dt("Debug", "Debug"),
            dt("serde::Deserialize", "Deserialize"),
            dt("serde::Serialize", "Serialize"),
        ];
        let actual = replace_line(line, &sorted_derives);
        let expected = "#[cfg_attr(all(feature = \"serde\", not(test)), derive(Debug, serde::Deserialize, serde::Serialize))]";
        assert_eq!(actual, expected);
    }

    fn assert_qualified_last(
        input: &str,
        expected: &str,
        order: Option<&str>,
        preserve: bool,
        already_sorted: bool,
    ) {
        let custom_order = order.map(crate::util::parse_order);
        let order_map = build_order_map(custom_order.as_ref());
        let input = format!("#[derive({input})]\n");
        let expected = format!("#[derive({expected})]\n");

        let source = if already_sorted { &expected } else { &input };
        let (_, new_lines) = sort_stdin(source, &order_map, preserve, true).unwrap();
        assert_eq!(
            new_lines.concat(),
            expected,
            "order: {order:?}, preserve: {preserve}",
        );
    }

    fn dt(s: &str, base_name: &str) -> DeriveTrait {
        DeriveTrait {
            s: s.into(),
            base_name: base_name.into(),
        }
    }

    #[test]
    fn test_sort_multiline_derive() {
        let input = r#"#[derive(
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Clone,
    Copy,
    Debug,
)]
struct MyStruct;
"#;
        let expected = r#"#[derive(
    Clone,
    Copy,
    Debug,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
)]
struct MyStruct;
"#;
        let order_map = build_order_map(None);
        let (_, new_lines) = sort_stdin(input, &order_map, false, false).unwrap();
        assert_eq!(new_lines.concat(), expected);
    }

    #[test]
    fn test_sort_multiline_cfg_attr_derive() {
        let input = r#"#[cfg_attr(
    feature = "serde",
    derive(
        Serialize,
        Deserialize,
        Debug,
    )
)]
struct MyStruct;
"#;
        let expected = r#"#[cfg_attr(
    feature = "serde",
    derive(
        Debug,
        Deserialize,
        Serialize,
    )
)]
struct MyStruct;
"#;
        let order_map = build_order_map(None);
        let (_, new_lines) = sort_stdin(input, &order_map, false, false).unwrap();
        assert_eq!(new_lines.concat(), expected);
    }
}
// sort-derives-disable-end
