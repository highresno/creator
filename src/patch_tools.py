# The viewer's tool registry (tools.js). After text.js, which keeps its own pointer handling and only reports to it.
cjs=rep(cjs,"function txTool(on){txToolOn=on;","function txTool(on){txToolOn=on;if(typeof ViewTools==='object')ViewTools.note('text',on);")
cjs=rep(cjs,"const typing=txEd&&txEd.L===L;if(typing&&txValues(L).box==='point')return;","const typing=txEd&&txEd.L===L;if(typing&&txValues(L).box==='point'||typeof ViewTools==='object'&&ViewTools.quiet())return;")
cjs=rep(cjs,"if(txReady)txOverlay(c,ox,oy);\n","if(txReady)txOverlay(c,ox,oy);if(typeof ViewTools==='object')ViewTools.draw(oc,c,ox,oy);\n")
cjs = append_canvas_script(cjs, 'tools.js')
