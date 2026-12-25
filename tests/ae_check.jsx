(function () {
  var dir = Folder.temp.fsName.replace(/\\/g, "/") + "/scatterfall/", lines = []; new Folder(dir).create();
  function log(s) { lines.push(s); var f = new File(dir + "log.txt"); f.encoding = "UTF-8"; f.open("w"); f.write(lines.join("\n")); f.close(); }
  app.beginSuppressDialogs(); var ok = false;
  try {
    if (app.project && (app.project.numItems > 0 || app.project.file)) { log("STOP: a project is open"); return; }
    app.newProject(); var pr = app.project; pr.save(new File(dir + "v2.aep")); pr.bitsPerChannel = 8;
    var W = 1920, H = 1080, FX = "SCTR Scatterfall";
    var pts = [[-700, 250], [-240, -240], [240, 240], [700, -250]], inn = [[0, 0], [-240, 0], [-240, 0], [-170, 170]], outt = [[170, -170], [240, 0], [240, 0], [0, 0]];
    function path(dx, dy) { var s = new Shape(), v = []; for (var i = 0; i < 4; i++) v.push([pts[i][0] + dx, pts[i][1] + dy]); s.vertices = v; s.inTangents = inn; s.outTangents = outt; s.closed = false; return s; }
    function open(v, i, o) { var s = new Shape(); s.vertices = v; s.inTangents = i; s.outTangents = o; s.closed = false; return s; }
    function mask(l, shape) { var q = l.property("ADBE Mask Parade").addProperty("ADBE Mask Atom"); q.property("ADBE Mask Shape").setValue(shape); q.maskMode = MaskMode.NONE; }
    var art = pr.items.addComp("Lettering", W, H, 1, 24, 25);
    var t = art.layers.addText("NOVA"), tp = t.property("ADBE Text Properties").property("ADBE Text Document"), d = tp.value;
    d.fontSize = 420; d.font = "Arial-Black"; d.fillColor = [1, 1, 1]; d.justification = ParagraphJustification.CENTER_JUSTIFY; tp.setValue(d);
    t.property("ADBE Transform Group").property("ADBE Position").setValue([960, 690]);
    var r = t.property("ADBE Effect Parade").addProperty("ADBE Ramp"); r.property(1).setValue([960, 380]); r.property(2).setValue([1, 0.8, 0.3, 1]); r.property(3).setValue([960, 700]); r.property(4).setValue([0.55, 0.33, 0.05, 1]);
    var rib = pr.items.addComp("Ribbon", W, H, 1, 24, 25);
    function ribbon(c) { var l = c.layers.addShape(), g = l.property("ADBE Root Vectors Group"); g.addProperty("ADBE Vector Shape - Group").property("ADBE Vector Shape").setValue(path(0, 0)); var s = g.addProperty("ADBE Vector Graphic - Stroke"); s.property("ADBE Vector Stroke Color").setValue([0.3, 1, 0.55, 1]); s.property("ADBE Vector Stroke Width").setValue(100); return l; }
    ribbon(rib);
    function comp(n, dur) { var c = pr.items.addComp(n, W, H, 1, dur, 25); c.layers.addSolid([0.035, 0.035, 0.05], "bg", W, H, 1); return c; }
    function add(l) { return l.property("ADBE Effect Parade").addProperty(FX); }
    function queue(c, a, b) { var q = pr.renderQueue.items.add(c); q.applyTemplate("Current Settings"); q.timeSpanStart = a; q.timeSpanDuration = b; q.outputModule(1).applyTemplate("Lossless"); q.outputModule(1).file = new File(dir + c.name + ".avi"); }
    var show = comp("show", 24), looks = [2, 4, 5, 6, 7, 8, 10, 11];
    for (var i = 0; i < looks.length; i++) {
      var l = show.layers.add(art); l.startTime = i * 3; l.inPoint = i * 3; l.outPoint = i * 3 + 3;
      if (looks[i] == 8) { mask(l, open([[620, 420], [300, 0]], [[0, 0], [-160, 200]], [[-330, -80], [0, 0]])); mask(l, open([[1300, 420], [1620, 0]], [[0, 0], [160, 200]], [[330, -80], [0, 0]])); }
      var f = add(l); f.property("Load a Look").setValue(looks[i]);
      if (looks[i] == 8) { f.property("Mask").setValue(1); f.property("Second Mask").setValue(2); }
      if (i == 0) { var n = []; for (var k = 1; k <= f.numProperties; k++) n.push(f.property(k).name); log("controls " + n.length + ": " + n.join(" | ")); }
      var s = f.property("Scatter %"); s.setValueAtTime(i * 3 + 0.3, 0); s.setValueAtTime(i * 3 + (looks[i] == 4 ? 0.8 : 2.6), 100);
      log("look " + looks[i] + " lifetime " + f.property("Lifetime (sec)").value);
    }
    queue(show, 0, 24);
    // Checks: one second per case, 25 frames each.
    var chk = comp("check", 12);
    function seg(n, src, set) { var l = src ? chk.layers.add(src) : ribbon(chk); l.startTime = 0; l.inPoint = n; l.outPoint = n + 1; if (set) set(add(l), l, n); return l; }
    seg(0, art, null); seg(1, art, function (f) {});
    seg(2, art, function (f) { f.property("Movement").setValue(2); f.property("Scatter %").setValue(100); });
    function along(f, l, n) { f.property("Mask").setValue(1); f.property("Order").setValue(6); f.property("Raggedness %").setValue(0); f.property("Scatter %").setValue(50); f.property("Movement").setValue(2); }
    seg(3, rib, function (f, l, n) { mask(l, path(960, 540)); along(f, l, n); });
    seg(4, null, function (f, l, n) { mask(l, path(0, 0)); along(f, l, n); });
    seg(5, art, function (f) { f.property("Scatter %").setValue(40); f.property("Lifetime (sec)").setValue(20); });
    seg(6, art, function (f) { f.property("Edge Glow %").setValue(150); f.property("Show Edge Only").setValue(1); f.property("Scatter %").setValue(40); f.property("Lifetime (sec)").setValue(20); });
    seg(7, art, function (f) { f.property("Show Grains Only").setValue(1); f.property("Scatter %").setValue(40); f.property("Lifetime (sec)").setValue(20); });
    seg(8, art, function (f) { var s = f.property("Scatter %"); s.setValueAtTime(8, 100); s.setValueAtTime(8.9, 0); });
    seg(9, art, function (f) { f.property("Load a Look").setValue(2); f.property("Movement").setValue(2); f.property("Scatter %").setValue(45); });
    queue(chk, 0, 10);
    var half = chk.duplicate(); half.name = "half"; half.resolutionFactor = [2, 2]; queue(half, 3, 7);
    pr.save(); pr.bitsPerChannel = 32; pr.save(new File(dir + "v2_32.aep")); pr.close(CloseOptions.DO_NOT_SAVE_CHANGES); log("DONE"); ok = true;
  } catch (e) { log("ERROR " + e.toString() + " line " + e.line); }
  app.endSuppressDialogs(false);
  if (ok) app.scheduleTask("app.quit()", 500, false);
})();
