# Chairbook — ER Diagram (SQLite Schema v2)

```mermaid
erDiagram
    installation_meta ||--o{ license_manifests : "entitled_by"
    branches ||--o{ chairs : "has"
    branches ||--o{ clinic_hours : "defines"
    branches ||--o{ document_series : "scopes"
    branches ||--o{ patients : "registers"
    users ||--o{ user_branches : "assigned_to"
    branches ||--o{ user_branches : "grants"
    users ||--o{ sessions : "authenticates"
    users ||--o{ staff_leave : "schedules"

    patients ||--o{ family_links : "links"
    patients ||--o{ medical_histories : "records"
    patients ||--o{ appointments : "books"
    patients ||--o{ tooth_findings : "charts"
    patients ||--o{ clinical_notes : "documents"
    patients ||--o{ treatment_plans : "receives"
    patients ||--o{ patient_consents : "signs"
    patients ||--o{ documents : "attaches"
    patients ||--o{ clinical_documents : "issued"
    patients ||--o{ invoices : "billed"
    patients ||--o{ receipts : "pays"
    patients ||--o{ privacy_requests : "requests"

    appointments }o--|| chairs : "occupies"
    appointments }o--|| users : "treated_by"
    appointments ||--o{ clinical_notes : "captures"

    treatment_plans ||--o{ treatment_plan_items : "contains"
    treatment_plans ||--o{ patient_consents : "version_consented"
    treatment_plan_items ||--o| invoice_items : "billed_once_via"
    clinical_notes ||--o{ clinical_notes : "addendum_parent"

    invoices ||--o{ invoice_items : "details"
    invoices ||--o{ advance_allocations : "settled_by"
    invoices ||--o{ credit_notes : "reversed_by"
    receipts ||--o{ advance_allocations : "allocates"
    receipts ||--o{ refunds : "refunded_by"

    lab_cases }o--|| laboratories : "sent_to"
    lab_cases }o--|| patients : "for_patient"
    lab_cases }o--o| treatment_plan_items : "linked_stage"

    recalls }o--|| patients : "reminds"
    perio_charts }o--|| patients : "measures"
    ortho_cases ||--o{ ortho_stages : "tracks"
    consumables ||--o{ consumable_batches : "stocked_in"
    consumable_batches ||--o{ consumable_usage : "consumed"
    instrument_sets ||--o{ sterilization_cycles : "sterilized_in"
    change_requests ||--o{ change_request_events : "history"
```
