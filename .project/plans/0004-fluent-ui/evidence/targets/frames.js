// Static design scenes. Change the URL fragment to inspect another frame.
const scene = location.hash.slice(1) || "overview";
const light = scene === "light";
const search = scene === "search";
const notebook = scene === "notebook";
const detail = scene === "detail";
const archive = scene === "archive";
const components = scene === "components";
const prefs = light || search || scene === "preferences";
const selected = prefs ? "Preferences" : detail || notebook ? "Notebook" : archive ? "Archive" : components ? "Components" : "Overview";
document.documentElement.classList.toggle("light", light);
document.body.classList.toggle("stacked", scene === "stacked");

const glyphs = {
  back:0xe72b, search:0xe721, menu:0xe700, min:0xe921, max:0xe922, close:0xe8bb,
  notebook:0xe82d, home:0xe80f, archive:0xe7b8, prefs:0xe713, components:0xe80a,
  pencil:0xe70f, add:0xe710, next:0xe76c, down:0xe70d, up:0xe70e, file:0xe8a5,
  words:0xe8d2, density:0xe8fd, info:0xe946, compass:0xe707, pages:0xe8c8,
  keyboard:0xe765, folder:0xe8b7, cloud:0xe753, check:0xe73e, palette:0xe790
};
function icon(name, style = "") {
  return '<i aria-hidden="true" class="i ' + style + '">' + String.fromCodePoint(glyphs[name]) + '</i>';
}
function book() { return '<span class="book"><span class="compass"></span></span>'; }
function button(label, symbol, primary) {
  return '<span class="button' + (primary ? " primary" : "") + '">' + (symbol ? icon(symbol) : "") + label + '</span>';
}
function toggle(on) {
  return '<span class="switch-wrap">' + (on ? "On" : "Off") + '<span class="switch ' + (on ? "on" : "") + '"></span></span>';
}
function row(symbol, title, description = "", end = icon("next", "end"), state = "") {
  return '<div class="row ' + state + '">' + icon(symbol) + '<div class="copy">' + title +
    (description ? '<small>' + description + '</small>' : "") + '</div>' + end + '</div>';
}
function card(title, description, body) {
  return '<section class="card"><div class="card-head"><h2>' + title + '</h2><p>' + description + '</p></div>' + body + '</section>';
}
function summary(mark, title, description, action = "") {
  return '<div class="summary">' + mark + '<div class="name"><b>' + title + '</b><small>' + description +
    '</small></div>' + (action ? '<div class="push">' + action + '</div>' : "") + '</div>';
}
function mark(symbol) { return '<span class="mark">' + icon(symbol) + '</span>'; }
const notes = [
  ["River walk observations", "Follow the eastern bank from the footbridge. Look for the new reed beds and mark a return route."],
  ["Trail kit checklist", "Map, notebook, pencil, water and spare batteries."],
  ["Ideas for the next outing", "Sketch the old railway arches and compare the stonework along the canal."]
];
const searchPanel = '<div class="results"><div class="result active">' + icon("file") +
  '<div>River walk observations<small class="subtle" style="display:block">Notebook</small></div></div>' +
  '<div class="hint">Enter to open &nbsp;·&nbsp; Esc to close</div></div>';
document.querySelector("#chrome").innerHTML = icon("back","desktop-back") +
  '<span class="mobile-nav">' + icon("menu") + 'Menu</span><span class="brand">Field Notes</span>' +
  '<div class="find ' + (search ? "open" : "") + '"><div class="findfield">' + icon("search") +
  (search ? '<span class="caret">river</span><span class="push">' + icon("close") + '</span>' : 'Search notes') +
  '</div>' + (search ? searchPanel : "") + '</div><div class="caption">' +
  icon("min") + icon("max") + icon("close") + '</div>';

const nav = [
  ["Overview","home","#e0b575"], ["Notebook","notebook","#83bfab"], ["Archive","archive","#c6a4df"],
  ["Preferences","prefs","#89b6d4"], ["Components","components","#dbac92"]
];
document.querySelector("#pane").innerHTML = '<div class="identity"><b class="avatar">FN</b>' +
  '<span><strong>Local workspace</strong><small>Field Notes</small></span></div>' +
  nav.map(([label,symbol,color], index) => (index === 3 ? '<div class="nav-divider"></div>' : "") +
  '<div class="nav ' + (selected === label ? "on" : "") + '"><i class="i" style="color:' +
  (light ? "#36625a" : color) + '">' + String.fromCodePoint(glyphs[symbol]) + '</i><span>' + label + '</span></div>').join("");

const compactRow = row("density","Compact note list","Show titles without the note preview.",toggle(false));
const countRow = row("words","Word count","Show a running count in the editor.",toggle(true));
function collection(index,title,count) {
  return '<div class="collection"><canvas class="land" data-land="' + index + '" width="400" height="180"></canvas>' +
    '<div class="legend"><strong>' + title + '</strong><small>' + count + '</small></div></div>';
}
function overview() {
  const recent = card("Recent notes","Pick up where you left off.", notes.map(([name,body], i) =>
    row("file",name,body.split(".")[0] + ".",icon("next","end"),scene === "hover" && i === 0 ? "hover" : "")).join(""));
  const reading = card("Reading and editing","Choose how your notes appear.",compactRow + countRow);
  const collections = card("Collections","Browse notes by where they’re kept.",
    '<div class="collections">' + collection(0,"Notebook","3 notes") + collection(1,"Archive","1 note") + '</div>');
  const workspace = card("Workspace","Adjust Field Notes and explore its controls.",
    row("prefs","Preferences") + row("components","Component gallery"));
  const groups = scene === "stacked" ? collections + recent + reading + workspace :
    '<div class="stack">' + recent + reading + '</div><div class="stack">' + collections + workspace + '</div>';
  return '<h1>Overview</h1>' + summary(book(),"Field notebook","3 active notes · 1 archived note",button("New note","add",true)) +
    '<div class="grid">' + groups + '</div>';
}
function notebookPage() {
  return '<h1>Notebook</h1><div class="rows">' +
    row("pencil","Start a note","Capture a new observation.",button("New note","add",true)) +
    '</div><h3>Active notes</h3><div class="rows">' +
    notes.map(([name,body], i) => row("file",name,body,icon("next","end"),i === 0 ? "hover" : "")).join("") +
    '</div><h3>Notebook options</h3><div class="rows">' + compactRow +
    row("archive","Archive","Browse the note you’ve set aside.") + '</div>';
}
function noteDetail() {
  return '<h1><span class="breadcrumb">Notebook</span> ' + icon("next") + ' River walk observations</h1>' +
    summary(mark("file"),"Active note","Available in this session",button("Archive note","archive")) +
    '<h3>Note editor</h3><section class="card"><div class="section-ed"><label>Title</label>' +
    '<div class="editor">' + notes[0][0] + '</div></div><div class="section-ed"><label>Note text</label>' +
    '<div class="editor multi">' + notes[0][1] + '</div><small class="subtle">' +
    notes[0][1].split(/\s+/).length + ' words</small></div></section><h3>Editor options</h3><div class="rows">' + countRow + '</div>';
}
function preferences() {
  return '<div class="prefs"><h1>Preferences</h1>' +
    summary(mark("prefs"),"Workspace preferences","Applies to this session of Field Notes.") +
    '<h3>Notebook</h3><div class="rows">' + compactRow + '</div><h3>Editor</h3><div class="rows">' + countRow +
    '</div><h3>Appearance</h3><div class="rows">' +
    row("palette","App theme","Follows the system appearance.",'<span class="state">' + (light ? "Light" : "Dark") + '</span>') +
    '</div><h3>Workspace</h3><div class="rows"><section class="card">' +
    row("info","Session details","View this workspace’s storage and note counts.",icon("up","end")) +
    '<div class="disclosed"><div>Storage<strong>In memory</strong></div><div>Active notes<strong>3</strong></div>' +
    '<div>Archived notes<strong>1</strong></div></div></section>' +
    row("back","Reset reading preferences","Your list and editor already use the defaults.",'<span class="button state">Reset</span>',"off") +
    '</div></div>';
}
function archivePage() {
  return '<h1>Archive</h1>' + summary(mark("archive"),"Archived notes","1 note set aside in this workspace.") +
    '<h3>Notes</h3><div class="rows">' +
    row("file","Spring route sketch","An early route draft, kept for reference.") + '</div>';
}
function componentPage() {
  return '<h1>Components</h1>' + summary(mark("components"),"Fluent controls","Try the controls used throughout Field Notes.") +
    '<h3>Buttons</h3><div class="rows">' +
    row("add","Primary","Create a new note in this workspace.",button("New note","add",true)) +
    row("notebook","Secondary","Open the active notebook.",button("Open notebook")) +
    row("back","Disabled","Reading preferences are already at their defaults.",'<span class="button state">Reset</span>',"off") +
    '</div><h3>Switches</h3><section class="card">' + compactRow + countRow +
    '</section><h3>Navigation</h3><div class="rows">' + row("archive","Archive","Open the archived collection.") + '</div>';
}
document.querySelector("#page").innerHTML = prefs ? preferences() : detail ? noteDetail() : notebook ? notebookPage() :
  archive ? archivePage() : components ? componentPage() : overview();

// Original small-scale field-map illustrations. Draw at twice the display density.
function drawMap(canvas) {
  const ctx = canvas.getContext("2d");
  const archive = canvas.dataset.land === "1";
  const w = canvas.width, h = canvas.height;
  ctx.fillStyle = archive ? "#564537" : "#314e49";
  ctx.fillRect(0,0,w,h);
  ctx.save();
  ctx.translate(archive ? 85 : 280, archive ? 45 : 140);
  ctx.rotate(archive ? -.33 : -.5);
  for (let level = 0; level < 47; level++) {
    const radius = 9 + level * 8;
    ctx.beginPath();
    for (let t = 0; t <= 260; t++) {
      const angle = t / 260 * 2 * Math.PI;
      const r = radius * (1 + .14 * Math.sin(3*angle + radius/95) + .085 * Math.cos(5*angle - radius/130));
      const x = r * Math.cos(angle) * 1.25, y = r * Math.sin(angle) * .78;
      if (t === 0) ctx.moveTo(x,y); else ctx.lineTo(x,y);
    }
    ctx.closePath();
    ctx.strokeStyle = archive ? (level%5 ? "#806d55" : "#a89573") : (level%5 ? "#56766b" : "#7f9d84");
    ctx.lineWidth = level%5 ? .9 : 1.9;
    ctx.stroke();
  }
  ctx.restore();
  ctx.beginPath();
  if (archive) {
    ctx.setLineDash([6,5]); ctx.moveTo(-16,85); ctx.bezierCurveTo(130,155,150,12,280,69); ctx.quadraticCurveTo(366,119,420,35);
  } else {
    ctx.moveTo(15,-12); ctx.bezierCurveTo(12,83,208,15,173,93); ctx.bezierCurveTo(135,163,280,130,307,198);
  }
  ctx.strokeStyle = archive ? "#ddc9a0" : "#9ed7d2"; ctx.lineWidth = archive ? 2.6 : 5; ctx.stroke();
}
document.querySelectorAll(".land").forEach(drawMap);
