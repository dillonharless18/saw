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

valid() { security find-identity -v -p codesigning | grep -q "\"$IDENTITY\""; }
# Identities with this name, trusted or not.
present() { security find-identity -p codesigning | sed -n '/Matching identities/,/identities found/p' | grep -c "\"$IDENTITY\"" || true; }

if valid; then
  echo "\"$IDENTITY\" is already set up. Nothing to do."
  exit 0
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

case "$(present)" in
  0)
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
    ;;
  1)
    # Imported by an earlier run that did not get as far as trusting it: carry on from there.
    echo "\"$IDENTITY\" is in your keychain but not yet trusted. Continuing from there."
    security find-certificate -c "$IDENTITY" -p "$KEYCHAIN" > "$WORK/cert.pem"
    ;;
  *)
    echo "There is more than one \"$IDENTITY\" in your keychain, left by earlier runs, so signing can't tell them apart." >&2
    echo "Run  sh scripts/dev-signing/remove.sh  to clear them, then run this again." >&2
    exit 1
    ;;
esac

echo "Marking it as trusted for code signing (macOS will ask for your password)..."
security add-trusted-cert -r trustRoot -p codeSign -k "$KEYCHAIN" "$WORK/cert.pem"

if ! valid; then
  echo "Setup did not finish: \"$IDENTITY\" is in your keychain but is not trusted for code signing." >&2
  echo "Either run this again and enter your password when macOS asks, or do the last step by hand:" >&2
  echo "  Keychain Access > login > My Certificates > \"$IDENTITY\" > Get Info > Trust > Code Signing: Always Trust" >&2
  echo "To back out instead: sh scripts/dev-signing/remove.sh" >&2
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
