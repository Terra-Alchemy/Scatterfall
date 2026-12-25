app.exitAfterLaunchAndEval = true;
(function () {
  var dir = Folder.temp.fsName.replace(/\\/g, "/") + "/scatterfall/", lines = []; new Folder(dir).create();
  function log(s) { lines.push(s); var f = new File(dir + "log7.txt"); f.encoding = "UTF-8"; f.open("w"); f.write(lines.join("\n")); f.close(); }
  app.beginSuppressDialogs();
  try {
    var cur = app.project && app.project.file ? app.project.file.fsName : "";
    if (app.project && (app.project.numItems > 0 || cur) && cur.indexOf("935734576782") < 0) { log("STOP: not my project"); return; }
    if (cur) app.project.save();
    app.newProject(); var pr = app.project; pr.save(new File(dir + "xo.aep")); pr.bitsPerChannel = 8;
    var W = 1920, H = 1080, N = 7, D = 3;
    var art = pr.items.addComp("Lettering", W, H, 1, N * D, 25);
    var t = art.layers.addText("NOVA"), tp = t.property("ADBE Text Properties").property("ADBE Text Document"), d = tp.value;
    d.fontSize = 420; d.font = "Arial-Black"; d.fillColor = [1, 1, 1]; d.justification = ParagraphJustification.CENTER_JUSTIFY; tp.setValue(d);
    t.property("ADBE Transform Group").property("ADBE Position").setValue([960, 690]);
    var r = t.property("ADBE Effect Parade").addProperty("ADBE Ramp"); r.property(1).setValue([960, 380]); r.property(2).setValue([1, 0.8, 0.3, 1]); r.property(3).setValue([960, 700]); r.property(4).setValue([0.55, 0.33, 0.05, 1]);
    function set(f, v) { for (var i = 0; i < v.length; i++) { var nth = v[i][2] || 1, hit = null; for (var k = 1; k <= f.numProperties; k++) if (f.property(k).name == v[i][0] && --nth == 0) { hit = f.property(k); break; }
      if (!hit) { log("missing " + v[i][0]); continue; } try { hit.setValue(v[i][1]); } catch (e) { log("could not set " + v[i][0] + ": " + e.toString()); } } }
    function build(name, match, amount, cases) {
      var c = pr.items.addComp(name, W, H, 1, N * D, 25); c.layers.addSolid([0.035, 0.035, 0.05], "bg", W, H, 1);
      for (var i = 0; i < N; i++) {
        var l = c.layers.add(art); l.startTime = i * D; l.inPoint = i * D; l.outPoint = (i + 1) * D;
        var f = l.property("ADBE Effect Parade").addProperty(match);
        if (i == 0 && name == "theirs") for (var k = 50; k <= f.numProperties; k++) { var s = k + " " + f.property(k).name; try { s += " = " + f.property(k).value; } catch (e) {} log(s); }
        set(f, cases[i]);
        var a = f.property(amount); a.setValueAtTime(i * D + 0.2, 0); a.setValueAtTime(i * D + 2.6, 100);
      }
      var q = pr.renderQueue.items.add(c); q.applyTemplate("Current Settings"); q.timeSpanStart = 0; q.timeSpanDuration = N * D; q.outputModule(1).applyTemplate("Lossless"); q.outputModule(1).file = new File(dir + name + ".avi");
    }
    var c = pr.items.addComp("extras_ours", W, H, 1, 50, 25), bg = c.layers.addSolid([0.12, 0.2, 0.3], "bg", W, H, 1);
    function idx(f, v) { for (var i = 0; i < v.length; i++) try { f.property(v[i][0]).setValue(v[i][1]); } catch (e) { log("could not set " + v[i][0] + " " + e.toString()); } }
    var D0 = ["Dust Amount %", 0], big = ["Size %", 300], K = [["base", []]], j;
    for (j = 2; j <= 7; j++) K.push(["material" + j, [["Load a Material", j + 1]]]);
    var sh = [3, 2, 7, 8, 9]; for (j = 0; j < 5; j++) K.push(["type" + sh[j], [["Shape", sh[j]], big, D0]]);
    K.push(["trails", [["Trails %", 100], ["Trail Length (sec)", 0.5]]], ["trails_mid", [["Trails %", 50], ["Trail Length (sec)", 0.2]]], ["embers", [["Ember Amount %", 200]]], ["side", [["Side Shading %", 100], big, D0]], ["contact", [["Contact Shading %", 100], big, D0]],
      ["shadow", [["Shadow %", 100], ["Shadow Distance", 20], big, D0]], ["edge_add", [["Edge Glow %", 200]]], ["edge_normal", [["Edge Glow %", 200], ["Edge Blend", 1], ["Edge Blend on Grains", 1], ["Edge Blend on Dust", 1]]], ["edge_mult", [["Edge Glow %", 200], ["Edge Blend", 4], ["Edge Blend on Grains", 4], ["Edge Blend on Dust", 4]]],
      ["own_dust", [["Use Dust's Own Settings Below", 1], ["Dust Size Variety %", 0], ["Dust Glitter %", 100]]], ["curve0", [["Fade Curve", 0], ["Fade Away %", 100]]], ["curve100", [["Fade Curve", 100], ["Fade Away %", 100]]], ["randop", [["Opacity Variety %", 100], ["Dust Opacity Variety %", 100]]], ["blur", [["Motion Blur %", 100], ["Shutter Angle", 360], ["Blur Quality", 3]]],
      ["fit", [["Fit Sizes to Layer", 1]]], ["quality1", [["Quality", 1]]], ["longevity400", [["Longevity %", 400]]], ["add", [["Grain Blend", 2], ["Dust Blend", 2]]], ["screen", [["Grain Blend", 3], ["Dust Blend", 3]]],
      ["compshutter", [["Motion Blur %", 100], ["Use Composition's Shutter", 1]]], ["under_real", []], ["under_ours", []], ["darken_backdrop", [["Grain Blend", 6], big, ["Overall Opacity %", 70]]], ["pictures", [["Shape", 6], ["Dust Shape", 6], ["Dust Picture Color %", 0], big, ["Dust Size", 20]]], ["heading_left_inward", [["Set Direction", 8]]], ["shadow_on", [["Shadow %", 60], ["Shadow Falls On", 2], ["Shadow Distance", 20], big, D0]], ["tied", []], ["tied_blur", [["Motion Blur %", 100], ["Shutter Angle", 360], ["Blur Quality", 3]]], ["ownspeed", [["Movement", 1]]], ["core", [["Center Shading %", 100], big, D0]], ["slow", [["Slow Start (sec)", 0.6]]]);
    var c0 = c; c.duration = 60; c.shutterAngle = 720;
    for (var i = 0; i < K.length; i++) {
      var under = null; if (i >= 32 && i <= 35) { under = c.layers.add(art); under.startTime = i; under.inPoint = i; under.outPoint = i + 1; under.name = "under" + i; under.enabled = i == 32; var tr = under.property("ADBE Transform Group"); tr.property("ADBE Position").setValue([800, 640]); tr.property("ADBE Scale").setValue([70, 90]); tr.property("ADBE Rotate Z").setValue(25); }
      var l = c.layers.add(art); l.startTime = i; l.inPoint = i; l.outPoint = i + 1; l.name = K[i][0]; if (under) l.property("ADBE Transform Group").property("ADBE Position").setValue([1000, 500]);
      var f = l.property("ADBE Effect Parade").addProperty("SCTR Scatterfall");
      if (i == 0) for (var k = 1; k <= f.numProperties; k++) log(k + " " + f.property(k).name);
      set(f, [["Load a Look", 14]]); set(f, K[i][1]); if (i == 33 || i == 34) f.property("Backdrop Layer").setValue(under.index);
      if (i == 35) { f.property("Picture Layer").setValue(under.index); f.property("Dust Picture Layer").setValue(under.index); }
      f.property("Scatter %").setValueAtTime(i, 0); f.property("Scatter %").setValueAtTime(i + 1, 100);
    }
    var n = []; for (i = 0; i < K.length; i++) n.push(i + "=" + K[i][0]); log(n.join(" ")); c.duration = K.length;
    var q = pr.renderQueue.items.add(c); q.applyTemplate("Current Settings"); q.timeSpanStart = 0.5; q.timeSpanDuration = K.length - 0.5; q.outputModule(1).applyTemplate("Lossless"); q.outputModule(1).file = new File(dir + "xo.avi");
    pr.save(new File(dir + "xo.aep")); log("DONE");
  } catch (e) { log("ERROR " + e.toString() + " line " + e.line); }
  app.endSuppressDialogs(false);
})();
