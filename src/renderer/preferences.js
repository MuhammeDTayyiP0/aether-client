"use strict";
// Portable preferences deliberately exclude accounts, profiles, custom addresses,
// bypass rules, autostart and listening interfaces.
function portablePreferences(input) {
  if (!input || input.version !== 1 || !input.settings) throw Error("Unsupported preferences");
  const values = input.settings;
  const clean = {};
  for (const key of ["autoReconnect","killSwitch","blockAds","ambientBg"]) {
    if (typeof values[key]!=="boolean") throw Error("Invalid preference: "+key);
    clean[key]=values[key];
  }
  if (![0,6,12,24].includes(values.subRefreshHours)) throw Error("Invalid interval");
  if (!Number.isInteger(values.tunMtu)||values.tunMtu<1280||values.tunMtu>1500) throw Error("Invalid MTU");
  clean.subRefreshHours=values.subRefreshHours;
  clean.tunMtu=values.tunMtu;
  return {version:1,settings:clean};
}
if (typeof module !== "undefined") module.exports=portablePreferences;
