//! Supported Amsterdam request grammar for the recorded worker.
pub fn referral(request: &str) -> Option<&'static str> {
    let normalized = request.trim().to_ascii_lowercase();
    let normalized = normalized.trim_end_matches('.');
    let constraint = normalized
        .strip_suffix(". prefer earliest arrival")
        .unwrap_or(normalized);
    match constraint {
        "my flight from amsterdam to london was cancelled. i need to be home tonight, but i cannot leave before 5 p.m"
        | "return home from amsterdam tonight. leave after 17:00"
        | "i need to leave after 17:00" => None,
        "my flight from amsterdam to london was cancelled. i can only depart after 22:00"
        | "return home from amsterdam tonight. leave after 22:00" => Some(
            "Neither supplier departure meets the 22:00 constraint. A travel specialist must review the case.",
        ),
        _ => Some(
            "The recorded worker cannot verify these constraints against its catalogue. A travel specialist must review the case.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::referral;

    #[test]
    fn only_recognized_requests_allow_booking() {
        assert!(referral("I need to leave after 17:00.").is_none());
        assert!(referral("I need to leave after 17:00. Prefer earliest arrival.").is_none());
        assert!(referral("Return home from Amsterdam tonight. Leave after 22:00").is_some());
        assert!(
            referral("I need to leave after 17:00, but only if there is wheelchair access.")
                .is_some()
        );
        assert!(referral("Please get me to Brussels.").is_some());
    }
}
