# Offline Ed25519 License Provisioning Exercise

Chairbook separates **buyer approval** from **vendor provisioning**. Features are enabled only by importing an Ed25519 cryptographically signed license manifest bound to the clinic's `installation_id`, `product`, `revision`, and optional expiry.

## Using the External Signing Tool (`chairbook-license-tool`)

Private signing keys stay **outside** the customer application.

```bash
# 1. Build the standalone vendor signing CLI
cargo build --release --bin chairbook-license-tool

# 2. Generate a real vendor Ed25519 keypair (KEEP vendor.key offline!)
./target/release/chairbook-license-tool keygen \
  --out-private ./vendor.key \
  --out-public ./vendor.pub

# 3. Configure the customer server with the PUBLIC key only
export CHAIRBOOK_MODE=customer
export CHAIRBOOK_VENDOR_PUBLIC_KEY="$(cat ./vendor.pub)"

# 4. Sign a license manifest bound to the clinic's Installation ID
./target/release/chairbook-license-tool sign \
  --private-key ./vendor.key \
  --installation-id "cb-demo-thane-smiles-0001" \
  --issued-to "Thane Smiles Dental Care" \
  --revision 2 \
  --modules "core,laboratory,recall_crm" \
  --expires-at "2027-12-31" \
  --out ./license_rev2.json

# 5. Verify offline before sending to the customer
./target/release/chairbook-license-tool verify \
  --public-key ./vendor.pub \
  --manifest ./license_rev2.json
```

## Importing into Chairbook
1. Sign in as **`buyer`** or **`owner`**.
2. Open **Modules & CRs → Offline Ed25519 Signed License Import**.
3. Paste `license_rev2.json` and click **Verify signature & import**.
4. Chairbook rejects:
   - Wrong `installation_id` or `product`
   - Invalid or tampered Ed25519 signature
   - Revision rollback (`revision <= current max revision`)
   - Expired manifest
   - Demo test keys inside `--mode customer`
   - Missing module dependencies

## Limitations of Offline Licensing
Because Chairbook requires no mandatory internet connection, offline verification cannot instantly revoke a compromised key or detect a clinic administrator who rolls back their entire VM/disk snapshot and system clock. Mitigate with short renewal windows for recurring subscriptions, key rotation (`key_id`), and contractual controls.
