#[must_use]
pub fn jq_number(value: f64) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }

    let scientific = format!("{:e}", value.abs());
    let sign = if value < 0.0 { "-" } else { "" };
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits = mantissa.replace('.', "");
    let exponent: i64 = exponent.parse().unwrap_or_default();
    let point = exponent + 1;
    let count = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    if point <= -4 || point > count + 15 {
        let (first, rest) = digits.split_at(1);
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        return format!(
            "{sign}{first}{fraction}e{exponent_sign}{:02}",
            exponent.unsigned_abs()
        );
    }

    if point <= 0 {
        let zeros = "0".repeat(usize::try_from(-point).unwrap_or_default());
        return format!("{sign}0.{zeros}{digits}");
    }

    let point = usize::try_from(point).unwrap_or_default();
    if point >= digits.len() {
        return format!("{sign}{digits}{}", "0".repeat(point - digits.len()));
    }

    let (whole, fraction) = digits.split_at_checked(point).unwrap_or((&digits, ""));
    format!("{sign}{whole}.{fraction}")
}

#[must_use]
pub fn one_decimal(value: f64) -> String {
    let rounded = jq_number((value * 10.0).round() / 10.0);
    if rounded.contains('.') {
        return rounded;
    }

    format!("{rounded}.0")
}

#[must_use]
pub fn seconds(value: f64) -> String {
    format!("{} s", one_decimal(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_jq_prints_them() {
        let printed: Vec<String> = [
            0.0,
            -0.0,
            7.0,
            4.3,
            2_147_483_648.0,
            1e16,
            1.5e16,
            1.5e300,
            7e-5,
            0.0007,
            -2.5e17,
        ]
        .into_iter()
        .map(jq_number)
        .collect();
        assert_eq!(
            printed,
            [
                "0",
                "-0",
                "7",
                "4.3",
                "2147483648",
                "1e+16",
                "15000000000000000",
                "1.5e+300",
                "7e-05",
                "0.0007",
                "-2.5e+17"
            ]
        );
    }
}
