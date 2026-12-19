use crate::errors::{ApiResult, AppError};
use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

pub fn default_prefix(doc_type: &str) -> &'static str {
    match doc_type {
        "patient" => "CB",
        "invoice" => "INV",
        "bill_of_supply" => "BOS",
        "receipt" => "RCP",
        "credit_note" => "CN",
        "debit_note" => "DN",
        "refund" => "RFN",
        "estimate" => "TP",
        "lab_case" => "LAB",
        "prescription" => "RX",
        "referral" => "REF",
        "summary" => "SUM",
        "cr" => "CR",
        _ => "DOC",
    }
}

/// Allocates the next sequential document number strictly inside an open write transaction.
/// Never uses MAX + 1 outside a transaction.
pub async fn next_document_number(
    tx: &mut Transaction<'_, Sqlite>,
    branch_id: &str,
    branch_code: &str,
    financial_year: &str,
    doc_type: &str,
) -> ApiResult<String> {
    // Ensure series row exists
    let existing: Option<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, prefix, next_number, padding FROM document_series
         WHERE branch_id = ? AND financial_year = ? AND doc_type = ?",
    )
    .bind(branch_id)
    .bind(financial_year)
    .bind(doc_type)
    .fetch_optional(&mut **tx)
    .await?;

    let (id, prefix, num, padding) = match existing {
        Some(row) => row,
        None => {
            let new_id = Uuid::new_v4().to_string();
            let pref = default_prefix(doc_type).to_string();
            sqlx::query(
                "INSERT INTO document_series (id, branch_id, financial_year, doc_type, prefix, next_number, padding)
                 VALUES (?, ?, ?, ?, ?, 1, 4)",
            )
            .bind(&new_id)
            .bind(branch_id)
            .bind(financial_year)
            .bind(doc_type)
            .bind(&pref)
            .execute(&mut **tx)
            .await?;
            (new_id, pref, 1i64, 4i64)
        }
    };

    let updated = sqlx::query(
        "UPDATE document_series SET next_number = next_number + 1 WHERE id = ? AND next_number = ?",
    )
    .bind(&id)
    .bind(num)
    .execute(&mut **tx)
    .await?;

    if updated.rows_affected() != 1 {
        return Err(AppError::conflict(
            "DB_BUSY",
            "Document sequence was busy; please retry.",
        ));
    }

    let formatted = match doc_type {
        "patient" => format!("{prefix}-{branch_code}-{num:0width$}", width = padding as usize),
        "cr" => format!("CR-{financial_year}-{num:0width$}", width = padding as usize),
        _ => format!(
            "{prefix}/{branch_code}/{financial_year}/{num:0width$}",
            width = padding as usize
        ),
    };
    Ok(formatted)
}
