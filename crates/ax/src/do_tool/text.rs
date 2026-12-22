pub(super) const START_LOCAL: &str = "do {path:\".\",code} opens this project. Create here with path:\"name.kicad_pro\",create:true. Settings: do {path,setup,save:true}.";
pub(super) const START_ATTACHED: &str = "Use do {code} on the open design. Add save:true for edits.";
pub(super) const BODY: &str = r#"Batch JS reads and edits. Return objects. Throws roll back design edits. Only persisted:true means saved. Fix refusals in place. Never discard to retry. Add look:"R1" to see a read or edit.
Review with parts and pad nets: return falcon.inspect({refill:true,layout:true}).
SPICE file in shell: falcon sim netlist circuit.cir --signal 'V(out)' --json
Parts: return falcon.find({ref:"R*"}). Move: falcon.apply("item.move",{ids:["R1"],dx:mm(1)}). Board commands use nm, find and measure use mm.
Design: return falcon.build({parts,nets,board:{place:"auto",size_mm:[w,h]},finish:true}). Labels: falcon.tryLabels. New symbol + footprint: return falcon.lib.create({library:"Local",register:true,brief:true,name,pins:[{number,type,at_mm,size_mm}]})."#;
