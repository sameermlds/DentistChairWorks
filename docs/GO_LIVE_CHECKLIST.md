# Go-Live Regulatory & Compliance Review Checklist (India)

> **Important**: Chairbook is delivered as a **sales demonstrator and software platform**. It does **not** make compliance claims. A qualified Indian legal, healthcare, tax (CA), and data-protection reviewer must validate current rules and their commencement dates before live clinical deployment.

## Official Starting Points for Review
- **Dental Council of India (DCI) Ethics**: Review applicable successor rules alongside the published 2014 Revised Dentists Code of Ethics Regulations: <https://dciindia.gov.in/Rule_Regulation/Gazette_Notification_reg_DCI_Revised_Dentists_Code_of_Ethics_Regulations_2014_27.06.2014.pdf>
- **GST & Invoicing (CBIC)**: <https://cbic-gst.gov.in/gst-invoice-rules.html>
- **Data Protection / Privacy (MeitY / DPDP Act rules)**: <https://www.meity.gov.in/>

## Pre-Production Checklist
- [ ] **Clinic & Practitioner Registrations**: Replace demo clinic name, legal entity, address, GSTIN, PAN, and Maharashtra/State Dental Council registration numbers.
- [ ] **Tax Profiles & GST Applicability**: Have a qualified CA confirm exempt healthcare services (e.g., SAC `999312`) vs taxable cosmetic services or retail oral-care goods (`HSN 3306`), effective dates, inclusive/exclusive pricing, and place-of-supply rules. Remove all illustrative demo tax profiles.
- [ ] **Signing & Attestation**: Chairbook's in-app note signing is an **in-app practitioner attestation**, **not** a certified Digital Signature Certificate (DSC) under the Information Technology Act, 2000. Validate whether statutory DSCs or wet signatures are required for specific records.
- [ ] **Consent & Guardian Authority**: Review consent template wording (English, Hindi, Marathi), minor/guardian age rules, and retention schedules.
- [ ] **Medical Records Retention & Legal Hold**: Confirm state/DCI/consumer-protection retention durations for adult and paediatric records, radiographs, and billing ledgers.
- [ ] **Biomedical Waste & Sterilization SOPs**: Confirm autoclave biological/chemical indicator testing frequency and clinic-specific quarantine/release procedures.
- [ ] **Privacy Notice, Access & Erasure Requests**: Finalize the clinic privacy notice, grievance officer contact, and record-release workflows (requester authority verification, timelines, fees if any).
- [ ] **Production Authentication & Secrets**: Start with `--mode customer`, configure a real production Ed25519 vendor public key (`CHAIRBOOK_VENDOR_PUBLIC_KEY`), disable demo passwords, enforce HTTPS, and enable full-disk encryption (BitLocker / FileVault / LUKS).
- [ ] **External Integrations**: Statutory e-invoicing/GSTR filing, live payment gateway verification, and SMS/WhatsApp providers are intentionally **not** wired into this offline demo.
