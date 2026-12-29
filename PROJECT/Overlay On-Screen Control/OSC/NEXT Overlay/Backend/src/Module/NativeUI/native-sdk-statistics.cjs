'use strict';
// These edits run only after the main and lazy bundle hashes have been checked.
const gate='window.__nextStatsUi';
const when=(live,stock)=>'('+gate+'?'+live+':'+stock+')';
function segment(source,start,end){
    const a=source.indexOf(start), b=source.indexOf(end,a+start.length);
    if(a<0||b<0)throw Error('Missing native Statistics template '+start);
    return source.slice(a,b);
}
exports.main=(add,source)=>{
    const patch=(name,anchor,value)=>add('SDK '+name,anchor,value);
    patch('Custom metric list','{id:_.Custom,name:"settings.gameplay.Custom",metrics:[',
        '{id:_.Custom,name:"settings.gameplay.Custom",metrics:window.__nextStatsUi?.ids||[');
    const cpu='{metricId:"cpuUtil",name:"perfmon.cpuUtil"';
    patch('hardware metric descriptors',cpu,'...(window.__nextStatsUi?.descriptors(f)||[]),'+cpu);
    patch('lock Custom','getMetricSet(){return void 0===this.perfmonData.activeMetricSetId?',
        'getMetricSet(){if(window.__nextStatsUi)return I.Np.Custom;return void 0===this.perfmonData.activeMetricSetId?');
    patch('ignore view hotkey','cyclePerfOverlayMetrics(){if(!this.perfmonData.isPerfOverlayVisible)',
        'cyclePerfOverlayMetrics(){if(window.__nextStatsUi)return;if(!this.perfmonData.isPerfOverlayVisible)');
    patch('lock persisted view','setMetricSet(Z){this.logger.info("setMetricSet:",Z)',
        'setMetricSet(Z){if(window.__nextStatsUi)Z=I.Np.Custom;this.logger.info("setMetricSet:",Z)');
    patch('initial selection','loadCustomMetricSet(){this.perfData[0]&&',
        'loadCustomMetricSet(){window.__nextStatsUi?.load(this.perfmonData);this.perfData[0]&&');
    patch('save selection','updateCustomMetricSet(){this.perfmonData.customMetrics.length=0',
        'updateCustomMetricSet(){window.__nextStatsUi?.save(this.perfData[0]);this.perfmonData.customMetrics.length=0');
    patch('live visibility','updateMetricVisibility(Z){void 0===Z.value',
        'updateMetricVisibility(Z){if(window.__nextStatsUi)return window.__nextStatsUi.visibility(Z);void 0===Z.value');
    patch('live HUD rows','this.activeMetrics.push($n)','(!window.__nextStatsUi||$n.visible)&&this.activeMetrics.push($n)');
    patch('drop stale metrics','Me.useCachedValue&&(void 0!==Me.value','!window.__nextStatsUi&&Me.useCachedValue&&(void 0!==Me.value');
    patch('refresh changed metric identities','Xe!==this.visibleMetricCount?(',
        '(window.__nextStatsUi?.changed(this,Ce,Se)||Xe!==this.visibleMetricCount)?(');
    patch('preserve frame time decimals','Q>0&&Me.category===I.TE.FPS?', 'Q>0&&Me.category===I.TE.FPS&&(!window.__nextStatsUi||Me.metricId!=="frameTime")?');
    patch('RAM display GB one decimal','Q>0&&"gpuVoltage"===Me.metricId?Q=this.round(Q,3).toFixed(3)',
        'window.__nextStatsUi&&Me.metricId==="ramUsedGiB"&&Number.isFinite(Q)?Q=this.round(Q,1).toFixed(1):Q>0&&"gpuVoltage"===Me.metricId?Q=this.round(Q,3).toFixed(3)');
    const hud=segment(source,'function Ae(rn,Di){if(1&rn){const Te=i.RV6();i.j41(0,"div",9)','function qe(rn,Di)');
    // Keep the original rotary directive, listeners and animation builder. Reserve
    // three extra binding slots before the original translation pipe slots.
    const live=hud.replace('i.nrm(30,"nv-divider")',
        'i.j41(30,"nv-rotary",18),i.bIt("selectionChanged",function(n){return window.__nextStatsUi.setFont(n)}),i.k0s(),i.nrm(31,"nv-divider")')
        .replace(/i\.bMT\((\d+),(\d+),/g,(_,index,offset)=>'i.bMT('+index+','+(Number(offset)+3)+',')
        .replace('Te.showCustomColorSection())','Te.showCustomColorSection()),i.R7$(),i.Y8G("title","Font")("input",window.__nextStatsUi.fonts)("initialState",window.__nextStatsUi.font)');
    patch('HUD font selector',hud,'const Ae='+when(live,hud)+';');
    patch('HUD font slots','i.DNE(2,Ae,31,38,"div",2)','i.DNE(2,Ae,32,41,"div",2)');
};
exports.menu=(add,source)=>{
    function template(selector,build){
        const start='selectors:[["'+selector+'"]],decls:';
        const original=segment(source,start,'},dependencies:');
        const split=original.indexOf('template:function(o,i){');
        const header='["fxLayout","row","fxLayoutAlign","space-between center",1,"font-body1","font-color-primary","next-view"]';
        const head=original.slice(0,split).replace(/\],$/,','+header+'],');
        const fn=original.slice(split+'template:'.length)+'}';
        const live=build(fn);
        add('SDK '+selector,original+'}',head.replace('decls:34,vars:27','decls:34,vars:32').replace('decls:5,vars:4','decls:7,vars:4')+'template:'+when(live,fn));
    }
    // The original Settings title, switch, shortcut, HUD navigation, checkboxes
    // and View All use the same component and projection slots as before.
    template('igo-performance',fn=>{
        const before=fn.slice(0,fn.indexOf('t.j41(15,'));
        const update=fn.slice(fn.indexOf('2&o&&'),fn.indexOf('t.R7$(6),t.Y8G("input"'));
        return before+
          't.j41(15,"div")(16,"div",34),t.EFF(17,"Statistics view"),t.j41(22,"span"),t.EFF(33,"Custom"),t.k0s()(),'+
          't.j41(18,"div",10),t.DNE(19,N,2,1,"ng-container",11),t.k0s(),t.DNE(20,B,5,2,"div",12),t.k0s(),'+
          't.nrm(21,"nv-divider"),t.j41(23,"div",8)(24,"nv-rotary",9),t.bIt("selectionChanged",function(n){return window.__nextStatsUi.setInterval(n)}),t.k0s()(),'+
          't.j41(25,"div",6),t.EFF(26),t.k0s(),t.nrm(27,"nv-divider"),t.j41(28,"div",14),t.EFF(29,"Plugins"),t.k0s(),'+
          't.j41(30,"nv-item-button",7),t.bIt("clicked",function(){return window.__nextStatsUi.togglePlugin()}),t.k0s(),'+
          't.j41(31,"div",6),t.EFF(32),t.k0s()()()),'+update+
          't.R7$(8),t.Y8G("ngForOf",i.metricSet),t.R7$(),t.Y8G("ngIf",!!i.showMoreString),'+
          't.R7$(4),t.Y8G("title","Update interval")("subTitle","")("input",window.__nextStatsUi.rates)("initialState",window.__nextStatsUi.rate),'+
          't.R7$(2),t.JRh(window.__nextStatsUi.status),t.R7$(4),t.Y8G("titleString","PawnIO")("subTitle",window.__nextStatsUi.plugin)("urlIcon",window.__nextStatsUi.expanded?"keyboard_arrow_up":"chevron_right"),'+
          't.R7$(2),t.JRh(window.__nextStatsUi.details))}';
    });
    template('igo-performance-metrics-menu',fn=>fn.replace(/t\.j41\(0,.*?t\.j41\(3,/,
        't.j41(0,"div",0)(1,"div",22),t.EFF(2,"Statistics view"),t.j41(5,"span"),t.EFF(6,"Custom"),t.k0s()(),t.j41(3,')
        .replace(/t\.R7\$\(2\),t\.Y8G\("input".*?t\.R7\$\(2\),/,'t.R7$(4),'));
    add('SDK available View All rows','if(g){if(g.category===r.TEj.DLSSFG',
        'if(g){if(window.__nextStatsUi&&!g.visible)return;if(g.category===r.TEj.DLSSFG');
    add('SDK menu startup','ngOnInit(){this.perfOverlayEnabled=this.perfMonService.getPerfOverlayVisiblity()',
        'ngOnInit(){window.__nextStatsUi?.open();this.perfOverlayEnabled=this.perfMonService.getPerfOverlayVisiblity()');
};
