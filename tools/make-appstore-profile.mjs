// Creates (or renews) the App Store provisioning profile "Phototek AppStore"
// for lu.webcms.phototek through the App Store Connect API, with the team's
// existing "Apple Distribution" certificate, and installs it on this Mac.
// tools/build-ios.sh exports with it (manual signing): cloud-managed signing
// fails with "Cloud signing permission error" for our API key.
// Ported from CasaFlow's scripts/make-appstore-profiles.mjs.
//
// Needs: an App Manager API key AuthKey_<id>.p8 in ~/.appstoreconnect/private_keys/
// and ASC_ISSUER_ID in ~/.appstoreconnect/phototek.env (or asc-api-key.env here).
// Run from the app folder:  node tools/make-appstore-profile.mjs
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import crypto from "node:crypto";

const NAME = "Phototek AppStore";
const IDENTIFIER = "lu.webcms.phototek";

const keyDir = `${homedir()}/.appstoreconnect/private_keys`;
const keyFile = readdirSync(keyDir)
  .filter((f) => /^AuthKey_.*\.p8$/.test(f))
  .sort()[0];
if (!keyFile) throw new Error(`No AuthKey_*.p8 in ${keyDir}`);
const keyId = process.env.ASC_KEY_ID || keyFile.replace(/AuthKey_(.*)\.p8/, "$1");
const key = readFileSync(`${keyDir}/AuthKey_${keyId}.p8`, "utf8");
const envFile = [`${homedir()}/.appstoreconnect/phototek.env`, "asc-api-key.env"].find((f) => existsSync(f));
if (!envFile) throw new Error("No ASC_ISSUER_ID: see the top of this script.");
const issuer = /ASC_ISSUER_ID\s*=\s*['"]?([^'"\r\n]+)/.exec(readFileSync(envFile, "utf8"))[1].trim();

const b64url = (b) => Buffer.from(b).toString("base64").replace(/=/g, "").replace(/\+/g, "-").replace(/\//g, "_");
const now = Math.floor(Date.now() / 1000);
const signingInput = `${b64url(JSON.stringify({ alg: "ES256", kid: keyId, typ: "JWT" }))}.${b64url(
  JSON.stringify({ iss: issuer, iat: now, exp: now + 1000, aud: "appstoreconnect-v1" }),
)}`;
const token = `${signingInput}.${b64url(crypto.sign("SHA256", Buffer.from(signingInput), { key, dsaEncoding: "ieee-p1363" }))}`;

async function api(method, path, body) {
  const res = await fetch(`https://api.appstoreconnect.apple.com${path}`, {
    method,
    headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  if (!res.ok) throw new Error(`${method} ${path} → ${res.status}: ${text.slice(0, 500)}`);
  return text ? JSON.parse(text) : {};
}

const certs = (await api("GET", "/v1/certificates?filter[certificateType]=DISTRIBUTION&limit=200")).data;
if (!certs.length) throw new Error("No DISTRIBUTION certificate on the account.");
console.log(`Distribution certificate(s): ${certs.map((c) => c.attributes.name).join(", ")}`);

const bundles = await api("GET", `/v1/bundleIds?filter[identifier]=${IDENTIFIER}&limit=200`);
const bundleId = bundles.data.find((b) => b.attributes.identifier === IDENTIFIER)?.id;
if (!bundleId) throw new Error(`Bundle ID ${IDENTIFIER} isn't registered on the developer portal.`);

for (const old of (await api("GET", "/v1/profiles?limit=200")).data.filter((p) => p.attributes.name === NAME)) {
  await api("DELETE", `/v1/profiles/${old.id}`);
}
const created = await api("POST", "/v1/profiles", {
  data: {
    type: "profiles",
    attributes: { name: NAME, profileType: "IOS_APP_STORE" },
    relationships: {
      bundleId: { data: { type: "bundleIds", id: bundleId } },
      certificates: { data: certs.map((c) => ({ type: "certificates", id: c.id })) },
    },
  },
});
const profile = created.data.attributes;
const dir = `${homedir()}/Library/MobileDevice/Provisioning Profiles`;
mkdirSync(dir, { recursive: true });
writeFileSync(`${dir}/${profile.uuid}.mobileprovision`, Buffer.from(profile.profileContent, "base64"));
console.log(`✓ ${NAME} (${IDENTIFIER}) → ${profile.uuid}.mobileprovision`);
