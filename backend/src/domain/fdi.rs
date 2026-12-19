//! FDI Two-Digit Dental Notation (ISO 3950) validation for permanent & primary dentition.

pub const PERMANENT_TEETH: &[&str] = &[
    "18", "17", "16", "15", "14", "13", "12", "11",
    "21", "22", "23", "24", "25", "26", "27", "28",
    "48", "47", "46", "45", "44", "43", "42", "41",
    "31", "32", "33", "34", "35", "36", "37", "38",
];

pub const PRIMARY_TEETH: &[&str] = &[
    "55", "54", "53", "52", "51",
    "61", "62", "63", "64", "65",
    "85", "84", "83", "82", "81",
    "71", "72", "73", "74", "75",
];

pub fn is_valid_single_fdi(code: &str) -> bool {
    PERMANENT_TEETH.contains(&code) || PRIMARY_TEETH.contains(&code)
}

/// Validates a tooth specification: single FDI, comma-separated multi-tooth FDIs, or "NONE"/"ALL"/"UPPER"/"LOWER".
pub fn validate_tooth_spec(spec: &str) -> Result<String, String> {
    let trimmed = spec.trim().to_uppercase();
    if trimmed.is_empty() || trimmed == "NONE" || trimmed == "ALL" || trimmed == "UPPER" || trimmed == "LOWER" {
        return Ok(if trimmed.is_empty() { "NONE".to_string() } else { trimmed });
    }
    let parts: Vec<&str> = trimmed.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Ok("NONE".to_string());
    }
    let mut normalized = Vec::new();
    for p in parts {
        if !is_valid_single_fdi(p) {
            return Err(format!("Invalid FDI tooth number '{p}'. Use permanent 11–48 or primary 51–85."));
        }
        if !normalized.contains(&p.to_string()) {
            normalized.push(p.to_string());
        }
    }
    Ok(normalized.join(","))
}

pub fn valid_surfaces_for_tooth(fdi: &str) -> &'static [&'static str] {
    if !is_valid_single_fdi(fdi) {
        return &["WHOLE"];
    }
    let pos = fdi.chars().nth(1).unwrap_or('1');
    let is_upper = matches!(fdi.chars().next(), Some('1' | '2' | '5' | '6'));
    match pos {
        '1' | '2' | '3' => {
            if is_upper {
                &["WHOLE", "M", "D", "La", "P", "I"]
            } else {
                &["WHOLE", "M", "D", "La", "L", "I"]
            }
        }
        _ => {
            if is_upper {
                &["WHOLE", "M", "D", "B", "P", "O"]
            } else {
                &["WHOLE", "M", "D", "B", "L", "O"]
            }
        }
    }
}

pub fn validate_surfaces(fdi_spec: &str, surfaces_csv: &str) -> Result<String, String> {
    let trimmed = surfaces_csv.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("WHOLE") {
        return Ok("WHOLE".to_string());
    }
    // If multi-tooth or special spec, allow generic standard codes.
    let valid_global = ["WHOLE", "M", "D", "O", "I", "B", "La", "L", "P", "MOD", "MO", "DO"];
    let single_valid = if is_valid_single_fdi(fdi_spec) {
        Some(valid_surfaces_for_tooth(fdi_spec))
    } else {
        None
    };
    let mut out = Vec::new();
    for raw in trimmed.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let canonical = match raw.to_ascii_uppercase().as_str() {
            "LA" => "La",
            "WHOLE" => "WHOLE",
            "M" => "M",
            "D" => "D",
            "O" => "O",
            "I" => "I",
            "B" => "B",
            "L" => "L",
            "P" => "P",
            _ => raw,
        };
        let ok = if let Some(list) = single_valid {
            list.contains(&canonical)
        } else {
            valid_global.contains(&canonical)
        };
        if !ok {
            return Err(format!("Surface '{raw}' is not valid for tooth '{fdi_spec}'."));
        }
        if !out.contains(&canonical.to_string()) {
            out.push(canonical.to_string());
        }
    }
    if out.is_empty() {
        Ok("WHOLE".to_string())
    } else {
        Ok(out.join(","))
    }
}

pub fn tooth_label(fdi: &str) -> &'static str {
    match fdi {
        "18" => "Upper right third molar",
        "17" => "Upper right second molar",
        "16" => "Upper right first molar",
        "15" => "Upper right second premolar",
        "14" => "Upper right first premolar",
        "13" => "Upper right canine",
        "12" => "Upper right lateral incisor",
        "11" => "Upper right central incisor",
        "21" => "Upper left central incisor",
        "22" => "Upper left lateral incisor",
        "23" => "Upper left canine",
        "24" => "Upper left first premolar",
        "25" => "Upper left second premolar",
        "26" => "Upper left first molar",
        "27" => "Upper left second molar",
        "28" => "Upper left third molar",
        "48" => "Lower right third molar",
        "47" => "Lower right second molar",
        "46" => "Lower right first molar",
        "45" => "Lower right second premolar",
        "44" => "Lower right first premolar",
        "43" => "Lower right canine",
        "42" => "Lower right lateral incisor",
        "41" => "Lower right central incisor",
        "31" => "Lower left central incisor",
        "32" => "Lower left lateral incisor",
        "33" => "Lower left canine",
        "34" => "Lower left first premolar",
        "35" => "Lower left second premolar",
        "36" => "Lower left first molar",
        "37" => "Lower left second molar",
        "38" => "Lower left third molar",
        "55" => "Upper right primary second molar",
        "54" => "Upper right primary first molar",
        "53" => "Upper right primary canine",
        "52" => "Upper right primary lateral incisor",
        "51" => "Upper right primary central incisor",
        "61" => "Upper left primary central incisor",
        "62" => "Upper left primary lateral incisor",
        "63" => "Upper left primary canine",
        "64" => "Upper left primary first molar",
        "65" => "Upper left primary second molar",
        "85" => "Lower right primary second molar",
        "84" => "Lower right primary first molar",
        "83" => "Lower right primary canine",
        "82" => "Lower right primary lateral incisor",
        "81" => "Lower right primary central incisor",
        "71" => "Lower left primary central incisor",
        "72" => "Lower left primary lateral incisor",
        "73" => "Lower left primary canine",
        "74" => "Lower left primary first molar",
        "75" => "Lower left primary second molar",
        _ => "Non-tooth / multiple teeth",
    }
}
