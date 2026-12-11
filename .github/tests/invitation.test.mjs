// Run with: node --test .github/tests/*.test.mjs
// The rules mirror crates/relay-client/src/invitation.rs on main. This folder
// sits under .github, which the Pages workflow leaves out of the website.
import test from 'node:test';
import assert from 'node:assert/strict';
import { BASE, fromFragment, fromNative, browserLink } from '../../invitation.mjs';

const ID = '4be44aef-8c98-4db6-a9d5-81c2eb311330';
const CHANNEL = '89e0480e-572b-4a5f-ad81-a097a312b512';
const SERVER = 'server=https%3A%2F%2Fchat.example.org';
const PROOF = `iid=${'ab'.repeat(32)}&hd=host-device&hf=${'cd'.repeat(32)}&vk=${'A'.repeat(43)}`;
const ACCESS = 'access=https%3A%2F%2Flogin.tailscale.com%2Fadmin%2Finvite%2Fabc123';
const ALT = 'alt=http%3A%2F%2F100.70.1.2%3A4580';
const IROH = `iroh=${'ef'.repeat(32)}&irelay=https%3A%2F%2Frelay.example.org%2F`;
const IT = `it=${'T'.repeat(22)}`;

// Links exactly as the app writes them, one per version it has ever written.
const OLDER = [
  `relay://join?v=1&${SERVER}&server_id=${ID}#invite=synthetic-code`,
  `relay://join?v=2&${SERVER}&server_id=${ID}#invite=synthetic-code&${ACCESS}`,
  `relay://join?v=3&${SERVER}&server_id=${ID}#invite=synthetic-code&${PROOF}`,
  `relay://join?v=4&${SERVER}&server_id=${ID}&${ALT}&${IROH}#invite=synthetic-code&${ACCESS}&${PROOF}&${IT}`,
  `relay://join?v=5&${SERVER}&server_id=${ID}&${ALT}#invite=synthetic-code&hp=proof_1`,
];
const V6 = `relay://join?v=6&${SERVER}&server_id=${ID}&ch=${CHANNEL}#invite=synthetic-code`;
const V6_FULL = `relay://join?v=6&${SERVER}&server_id=${ID}&ch=${CHANNEL}&${ALT}&${IROH}#invite=synthetic-code&${ACCESS}&${PROOF}&${IT}&hp=proof_1`;

const wrapper = native => BASE + '#' + native.slice('relay://join?'.length).replace('#', '&');
const refused = fragment => assert.throws(() => fromFragment(fragment), undefined, fragment);

test('links of versions 1 to 5 pass through unchanged', () => {
  for (const native of OLDER) {
    assert.equal(fromNative(native), native);
    assert.equal(browserLink(native), wrapper(native));
    assert.equal(fromFragment(new URL(wrapper(native)).hash), native);
  }
});

test('a version 6 web link opens as the app link with the channel in the query', () => {
  assert.equal(fromFragment(`#v=6&${SERVER}&server_id=${ID}&ch=${CHANNEL}&invite=synthetic-code`), V6);
  assert.equal(fromFragment(new URL(wrapper(V6_FULL)).hash), V6_FULL);
});

test('a version 6 app link becomes the same web link the app writes', () => {
  for (const native of [V6, V6_FULL]) {
    assert.equal(fromNative(native), native);
    assert.equal(browserLink(native), wrapper(native));
  }
  // Short enough for a Discord button, as the app's own test requires.
  assert.ok(browserLink(V6).length < 300);
});

test('version 6 needs no channel, route, proof or host identity', () => {
  const plain = `relay://join?v=6&${SERVER}&server_id=${ID}#invite=synthetic-code`;
  assert.equal(fromNative(plain), plain);
  assert.equal(fromNative(`${plain}&hp=proof_1`), `${plain}&hp=proof_1`);
});

test('a channel is refused in every version before 6', () => {
  const fragment = new URL(wrapper(V6)).hash;
  for (const version of ['1', '4']) refused(fragment.replace('v=6', `v=${version}`));
  refused(`${fragment.replace('v=6', 'v=5')}&hp=proof_1`);
  for (const native of OLDER) {
    assert.throws(() => fromNative(native.replace('#', `&ch=${CHANNEL}#`)), undefined, native);
  }
});

test('a malformed, empty or repeated channel is refused', () => {
  const fragment = new URL(wrapper(V6)).hash;
  for (const bad of ['', 'a%2Fb', 'a+b', 'a%20b', '%C3%A4', 'x'.repeat(129)]) {
    refused(fragment.replace(CHANNEL, bad));
  }
  refused(`${fragment}&ch=again`);
  assert.equal(fromFragment(fragment.replace(CHANNEL, 'x'.repeat(128))), V6.replace(CHANNEL, 'x'.repeat(128)));
});

test('the channel belongs to the query of an app link, never to its secret part', () => {
  assert.throws(() => fromNative(`relay://join?v=6&${SERVER}&server_id=${ID}#invite=synthetic-code&ch=${CHANNEL}`));
});

test('version 6 keeps the rules for routes, proofs and host identity', () => {
  const fragment = new URL(wrapper(V6_FULL)).hash;
  refused(fragment.replace(`&${IT}`, ''));
  refused(fragment.replace('&hd=host-device', ''));
  refused(fragment.replace('hp=proof_1', 'hp=not*valid'));
  refused(fragment.replace('login.tailscale.com', 'login.example.com'));
});

test('unknown versions and fields are still refused', () => {
  const fragment = new URL(wrapper(V6)).hash;
  refused(fragment.replace('v=6', 'v=7'));
  refused(`${fragment}&extra=1`);
  refused(`#v=1&${SERVER}&server_id=${ID}`);
});
