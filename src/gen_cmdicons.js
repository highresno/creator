// generates cmdicons.js: one Hugeicons Free 4.5.0 icon per search command (Magnus: icons on everything in search)
const m=require('@hugeicons/core-free-icons');
const MAP={ // exact id, or a prefix ending in '.' / '_'
 'view.frame_comp':'CenterFocus','view.frame_selected':'FocusPoint','view.frame_all':'ArrowExpand01','view.actual_pixels':'ZoomInArea',
 'view.rulers':'Ruler','view.outlines':'AlignSelection','view.pixel_grid':'Grid','view.dots':'DashedLineCircle','view.clean':'ViewOff',
 'guide.off':'GridOff','guide.':'GridTable',
 'edit.undo':'Undo02','edit.redo':'Redo02','edit.deselect':'CursorRemoveSelection01','file.import':'FileImport','file.new_project':'FileAdd','app.settings':'Settings01',
 'layer.duplicate':'Copy01','layer.split':'Scissor','layer.solo':'Target02','area.maximize':'ArrowExpand01','layer.solo_viewer':'Image01','layer.trim_start':'PathfinderTrim','layer.trim_end':'PathfinderTrim','layer.rename':'Edit02','comp.rename':'Edit02','track.rename':'Edit02','name.reset':'Undo02','effect_name.rename':'Edit02','nodes.rename_graph':'Edit02','nodes.rename_group':'Edit02',
 'layer.label_colour':'Tag01','layer.delete':'Delete02','layer.remove_all_effects':'MagicWand01','layer.center_anchor':'AnchorPoint',
 'layer.reset_position':'Move01','layer.reset_rotation':'Rotate01','layer.reset_scale':'ResizeField',
 'key.clear':'Eraser01','key.clear_':'Eraser01','key.delete_selected':'Delete02','key.scale_selected':'ArrowExpand01','key.':'Diamond',
 'time.play':'Play','time.start':'Previous','time.end':'Next','time.auto_key':'Record',
 'timeline.frame_all':'ArrowExpand01','timeline.frame_selected':'FocusPoint','timeline.show_keyed':'Diamond01','timeline.show_audio':'MusicNote01','timeline.show_':'View',
 'track.hidden':'View','track.colour':'PaintBoard','comp.switch':'Layers01','comp.new':'AddSquare','media.new_comp':'Layers01','layer.replace_source':'Exchange01','track.locked':'SquareLock02','track.pin':'Pin',
 'media.bins':'SidebarLeft','media.details':'SidebarRight','media.grid':'GridView','media.list':'ListView',
 'effect.gaussian_blur':'Blur','effect.effect_nodes':'WorkflowSquare01','nodes.add_blend':'Blend','nodes.add_math':'Calculator','nodes.add_reroute':'Route01','nodes.add_frame':'SquareDashed','nodes.add_inputs':'Login01','nodes.add_layer_input':'Layers01','nodes.arrange':'DistributeHorizontalCenter','nodes.pull_out':'Unlink01','nodes.new_graph':'Add01','nodes.duplicate_graph':'Copy01','nodes.pin':'Pin','nodes.delete_graph':'Delete02','nodes.add_gaussian_blur':'Blur','nodes.expose':'Plug01','nodes.':'WorkflowSquare01','effect.curves':'EaseCurveControlPoints','effect.gradient_map':'Colors','effect.map_range':'SlidersHorizontal','nodes.add_curves':'EaseCurveControlPoints','nodes.add_gradient_map':'Colors','nodes.add_map_range':'SlidersHorizontal','effect.':'MagicWand01',
 'layer.new_adjustment':'Contrast','layer.new_empty':'Crosshair','layer.new_solid':'PaintBucket','layer.parent':'Link01','layer.clear_parent':'Unlink01',
 'text.new':'Text','text.tool':'CursorText','text.edit':'TextSelection','text.load_font':'TextFont','text.animate_':'TextCreation','text.animate_pos':'Move01','text.animate_scale':'ResizeField','text.animate_rot':'Rotate01','text.animate_blur':'Blur','text.animate_fill':'TextColor','text.animate_track':'TextTracking','text.animate_ax_wght':'TextBold','text.animate_ax_wdth':'LetterSpacing','text.animate_ax_slnt':'TextItalic','text.animate_op':'View','effect.text':'Text','effect.text_animator':'TextCreation','media.text':'Text',
 'km.marker':'Flag02','km.duplicate_move':'Copy01','km.show_keyed':'KeyframesMultiple','marker.delete':'Delete02','marker.delete_':'Delete02','marker.rename':'Edit02','marker.colour':'Tag01','marker.next':'Next','marker.prev':'Previous','marker.range':'PathfinderTrim','marker.':'Flag02',
 'value.pick':'Link01','value.expression_toggle':'ViewOff','value.expression_bake':'Diamond','value.expression_remove':'Delete02','value.expression':'SourceCode', 'value.copy_value':'Copy01','value.paste_driver':'Link04','value.remove_driver':'Unlink04','value.select_driven':'Target03',
 'timeline.search_values':'Search01','layer.sound':'VolumeHigh','layer.sound_off':'VolumeOff',
 'media.adjustment':'Contrast','media.empty':'Crosshair','media.solid':'PaintBucket',
 'media.video':'Video01','media.sequence':'FilmRoll01','media.image':'Image01','media.audio':'MusicNote01','media.comp':'Layers01','media.shape':'Shapes',
};
const svg=n=>{const d=m[n+'Icon'];if(!d)throw new Error('missing '+n);return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'+d.map(([t,a])=>'<'+t+' '+Object.entries(a).filter(([k])=>!/^(key|stroke|strokeWidth|strokeLinecap|strokeLinejoin)$/.test(k)).map(([k,v])=>k.replace(/[A-Z]/g,c=>'-'+c.toLowerCase())+'="'+v+'"').join(' ')+'/>').join('')+'</svg>'};
const out={};for(const [k,n] of Object.entries(MAP))out[k]=svg(n);
require('fs').writeFileSync(__dirname+'/cmdicons.js','// generated by gen_cmdicons.js: one icon per search command (Hugeicons Free 4.5.0)\nconst CMD_ICONS='+JSON.stringify(out)+';\n'+
"function cmdIcon(id){if(CMD_ICONS[id])return CMD_ICONS[id];let best=null;for(const k in CMD_ICONS)if(/[._]$/.test(k)&&id.startsWith(k)&&(!best||k.length>best.length))best=k;return best?CMD_ICONS[best]:null}\n");
