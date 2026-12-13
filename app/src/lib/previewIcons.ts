// Original sample artwork, served only by the offline browser preview.
// Stand-ins for the icons the desktop app reads from the hosts and game client.
const icons: Record<string, [string, string, string]> = {
  dbm: ["#eb502d", "#450e20", `
    <path fill="#ffae42" d="M22 33Q1 32 9 6q2 14 16 15m17 12Q63 32 55 6q-2 14-16 15"/>
    <path fill="#ffe6bd" d="M14 36a18 19 0 1 1 36 0l-3 8-6 2v7h-4v-5h-3v6h-4v-6h-3v5h-4v-7l-6-2z"/>
    <path fill="#431729" d="M18 29l11 4q-4 13-11 3zm28 0-11 4q4 13 11 3zM32 37l4 6h-8Z"/>`],
  plater: ["#44677e", "#101321", `
    <g stroke="#0a101a" stroke-width="3">
      <rect x="6" y="12" width="47" height="11" rx="3" fill="#ff6355"/>
      <rect x="14" y="27" width="46" height="11" rx="3" fill="#fbc464"/>
      <rect x="5" y="42" width="42" height="11" rx="3" fill="#70df9a"/>
    </g><path fill="#ffe9aa" d="M32 8l4-6h-8Z"/>`],
  questie: ["#ac6e28", "#422317", `
    <path fill="#ffda82" opacity=".45" d="M4 18l14-8 27 8 15-8v36l-15 8-27-8-14 8Z"/>
    <path fill="#ffe679" stroke="#78330c" stroke-width="3" d="M22 8l10-4 10 4-6 33h-8Z"/>
    <circle cx="32" cy="51" r="7" fill="#ffde59" stroke="#78330c" stroke-width="3"/>`],
  castbars: ["#7e57ba", "#221343", `
    <circle cx="30" cy="32" r="19" fill="none" stroke="#daaeff" stroke-width="2"/>
    <path fill="#f0d8ff" d="m42 4-29 32h14l-6 24 30-35H36Z"/>
    <path fill="#a458ff" d="m7 45 39-2-5 5H7Z"/>`],
  details: ["#ed7544", "#72202e", `
    <path d="M11 51V35h10v16zm16 0V23h10v28zm16 0V12h10v39z" fill="#ffedb0"/>
    <path d="M9 28Q30 21 40 6" stroke="#fff9ce" stroke-width="3" fill="none"/>`],
  leatrix: ["#3aa0ab", "#143155", `
    <path fill="#b7f2ec" d="M15 11h12v33h23v9H15Z"/>
    <path fill="#f9c66d" d="M41 11h7v8h8v7h-8v8h-7v-8h-8v-7h8Z"/>`],
  tomtom: ["#63ad7b", "#144141", `
    <circle cx="32" cy="32" r="24" fill="#16333e" stroke="#ebc76a" stroke-width="3"/>
    <path fill="#ffe482" d="m12 47 39-34-12 40-9-16Z"/>`],
  atlasloot: ["#437098", "#152435", `
    <path fill="#e4af64" d="M8 21l12-8h33l4 9v28H8Z"/><path fill="#72402c" d="M11 27h42v5H11zm4 10h34v10H15z"/>
    <rect x="27" y="27" width="10" height="14" rx="2" fill="#ffe791"/>`],
  weakauras: ["#9f47ab", "#321238", `
    <path d="M3 32q29-40 58 0-29 40-58 0" fill="#e7bdff"/>
    <circle cx="32" cy="32" r="15" fill="#813ac6"/><circle cx="32" cy="32" r="9" fill="#231343"/>
    <circle cx="37" cy="27" r="4" fill="#f5e0ff"/>`],
  bagnon: ["#c88645", "#40292b", `
    <rect x="23" y="9" width="18" height="15" rx="6" fill="none" stroke="#ffce73" stroke-width="5"/>
    <rect x="11" y="19" width="42" height="37" rx="7" fill="#a44524" stroke="#edb360" stroke-width="3"/>
    <path d="M12 24q20 24 40 0" fill="#f8bc6a"/><rect x="28" y="30" width="8" height="13" fill="#ffdc80"/>`],
  baganator: ["#586cc9", "#232946", `
    <path d="M10 20l22-11 22 11v25L32 56 10 45Z" fill="#819fee" stroke="#d4deff" stroke-width="3"/>
    <path d="m10 20 22 12 22-12M32 32v24" fill="none" stroke="#d4deff" stroke-width="3"/>`],
};

export function previewIcon(id: string) {
  const [light, dark, shape] = icons[id];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
    <radialGradient id="bg" cx=".4" cy=".3" r=".8"><stop stop-color="${light}"/><stop offset="1" stop-color="${dark}"/></radialGradient>
    <rect fill="url(#bg)" width="64" height="64"/>${shape}</svg>`;
  return "data:image/svg+xml;base64," + btoa(svg);
}
