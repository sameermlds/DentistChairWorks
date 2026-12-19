# Timed 5-Minute Sales Demo Walkthrough — Thane Smiles Dental Care

**Password for all fictional demo role accounts:** `Chairbook@2026`  
**Seeded practice:** Thane Smiles Dental Care (Naupada Main Clinic: Chair 1 & Chair 2; Ghodbunder Road Branch: GBR Chair 1 & GBR Chair 2; 40 synthetic patients; 6 weeks of linked history).

## Minute 0:00–1:00 — Reception & Conflict Check
1. Sign in as **`reception`** (`Priya Jadhav`).
2. Land directly on **Chair Schedule**. Show the clean time grid, narrow **Waiting list**, and single prominent **Book visit** button.
3. Click **Book visit** (or press `N`) → select **Siddharth Patil** → **Chair 2** → **10:00** → **30 mins** → Confirm.
4. Click **Book visit** again for another patient at **Chair 2** **10:00** → Observe the exact conflict message:
   > *Chair 2 is occupied from 10:00 to 10:30. Choose 10:30 or see available chairs.*
   Note the clickable genuinely free alternatives — and that the draft is preserved.
5. Open **Patients & Enquiries** → search **`9820111222`** → prove **Aarav Joshi**, **Kavya Joshi**, and **Sunita Joshi** are **distinct patient records** sharing one family phone.
6. Click **Waiting display** to show the privacy-safe board (tokens and initials only).
7. Click **Arrived** on Siddharth Patil's appointment.

## Minute 1:00–2:30 — Dentist Chairside & FDI Odontogram
1. Sign out and sign in as **`dentist`** (`Dr. Meera Deshmukh`).
2. Open **Chairside Chart** → select **Siddharth Patil**. Notice the persistent identity strip and allergy status (`No allergies reported` vs `unknown` vs `Allergy: Penicillin` on Rajendra Gokhale).
3. Click **FDI Tooth 36** (lower-left first permanent molar) on the anatomical SVG odontogram. Toggle **Permanent / Mixed / Primary** and **Textual Chart**.
4. Record a finding (`Deep occlusal caries`, surface `O`) and click **Save finding on tooth 36**.
5. Click **New plan** → create the two-stage **₹6,000** plan (`Stage 1: ₹2,000`, `Stage 2: ₹4,000`).
6. Open **Treatment Plans** → **Accept** both stages → **Capture consent v1**. Emphasize: *Accepted estimates do NOT change billed revenue.*
7. Open **Clinical Notes** → link Stage 1 → enter procedure note → **Sign & lock note**. Explain this is an in-app attestation (immutable).

## Minute 2:30–3:45 — Billing, Advance Allocation & Lab Case
1. Sign in as **`billing`** (or stay on `owner`).
2. Open **Billing & Receipts** → **Record payment / advance** → Siddharth Patil → **₹1,000 UPI** advance.
3. Switch to **Unbilled Stages** → click **Raise bill** on Stage 1 (**₹2,000**).
4. On **Invoices** → click **Apply advance** (allocates ₹1,000; NO duplicate collection!) → click **Collect** → **₹500 Cash**.
5. Point to the ruled summary bar:
   - **₹2,000.00** Invoiced · **₹1,500.00** Net Receipts · **₹500.00** Due · **₹0.00** Unallocated Advance · **₹4,000.00** Still Planned.
6. Click **Print** on the bill to show clean clinic letterhead with **no clinical details**.
7. Open **Dental Lab** → show the seeded **overdue lab case** for Snehal Kulkarni's crown (`26`). Open a linked case for Siddharth's tooth `36`.

## Minute 3:45–4:30 — Traceability, Addendum & Access Control
1. Go to **Reports & Trace** → **Receivable Ageing** → click **Trace** on the **₹500.00 due** invoice.
2. Follow the chain from invoice → receipt → advance allocation → plan stage → consent → signed note on tooth `36`.
3. As **`dentist`**, add a **+ Addendum** to the signed note on tooth `36` and verify the original survives untouched.
4. Sign in as **`reception`** → try navigating directly or opening `/api/v1/clinical/patients/<id>/chart` → verify **403 CLINICAL_ACCESS_DENIED** and that it is logged in **Audit & Backup → Security Denials** without clinical text.

## Minute 4:30–5:00 — Duplicate Guard & Core-Only Preview
1. In **Clinic Setup → Procedures & Fees**, try adding code `RCT01` → show duplicate warning offering the existing procedure while preserving your draft.
2. In the top **DEMO** banner, click **Presenter preview: Core only** → watch **Dental Lab**, **Recalls**, and **Stock & Sterilization** vanish from navigation while core notes, consent, billing, and read-only historical lab reports remain fully intact!
3. Click **All Modules** to restore the full demo.
