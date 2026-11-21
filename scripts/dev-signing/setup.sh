#!/bin/sh
# One-time setup, run by you (it changes your login keychain and macOS asks
# for your password): creates a self-signed code-signing identity named
# "SAW Dev" so dev builds of SAW keep one signature across rebuilds.
#
# What it does:
#   1. makes a certificate and private key that can only sign code
#   2. imports them into your login keychain
#   3. marks the certificate as trusted for code signing, for your user only
#
# It does not make your Mac trust anyone else's software. To undo it, delete
# "SAW Dev" (certificate and private key) in Keychain Access > login.
#
# Usage: sh scripts/dev-signing/setup.sh

set -eu

IDENTITY="SAW Dev"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-identity -v -p codesigning | grep -q "\"$IDENTITY\""; then
  echo "\"$IDENTITY\" is already set up. Nothing to do."
  exit 0
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

cat > "$WORK/cert.conf" <<CONF
[req]
distinguished_name = name
x509_extensions = code_signing
prompt = no

[name]
CN = $IDENTITY

[code_signing]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CONF

# The system's own openssl (LibreSSL) writes a .p12 the keychain can read.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout "$WORK/key.pem" -out "$WORK/cert.pem" -config "$WORK/cert.conf" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$WORK/key.pem" -in "$WORK/cert.pem" \
  -name "$IDENTITY" -out "$WORK/identity.p12" -passout pass:saw-dev

echo "Importing \"$IDENTITY\" into your login keychain..."
security import "$WORK/identity.p12" -k "$KEYCHAIN" -P saw-dev -T /usr/bin/codesign

echo "Marking it as trusted for code signing (macOS will ask for your password)..."
security add-trusted-cert -r trustRoot -p codeSign -k "$KEYCHAIN" "$WORK/cert.pem"

if ! security find-identity -v -p codesigning | grep -q "\"$IDENTITY\""; then
  echo "Setup did not finish: \"$IDENTITY\" is not listed as a valid code-signing identity." >&2
  echo "Nothing else was changed. Tell Claude what the lines above say." >&2
  exit 1
fi

# Prove it can sign, on a throwaway copy of a small system tool.
cp /bin/echo "$WORK/probe"
if codesign --force --sign "$IDENTITY" "$WORK/probe"; then
  echo
  echo "Done. Dev builds of SAW will now be signed as \"$IDENTITY\"."
  echo "On the next launch macOS asks about the Keychain once more; choose Always Allow and it will stick."
else
  echo "The identity exists but signing failed. Tell Claude what the lines above say." >&2
  exit 1
fi
