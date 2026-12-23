import assert from "node:assert/strict";
import { microphoneStandIn, systemDefaultMicrophone } from "./microphones";

const devices = [
  { name: "Default", is_default: true },
  { name: "Laptop", is_default: true },
  { name: "Webcam", is_default: false },
];

assert.equal(systemDefaultMicrophone(devices), "Laptop");

// The chosen one is there, or nothing was chosen.
assert.equal(microphoneStandIn("Webcam", ["Laptop"], devices), null);
assert.equal(microphoneStandIn("Default", ["Webcam"], devices), null);
assert.equal(microphoneStandIn(null, [], devices), null);

// The first connected backup, in their order.
assert.deepEqual(microphoneStandIn("Headset", ["Desk", "Webcam"], devices), {
  name: "Webcam",
  backup: true,
});
assert.deepEqual(microphoneStandIn("Headset", ["Desk"], devices), {
  name: "Laptop",
  backup: false,
});

// Not loaded yet: say nothing.
assert.equal(microphoneStandIn("Headset", [], devices.slice(0, 1)), null);

console.log("microphones: all assertions passed");
