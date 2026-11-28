"use strict";
// One graph per player. Selecting a channel duplicates it to both speakers.
function channelRouter(context,source){
 const stereo=context.createGain(),split=context.createChannelSplitter(2),merge=context.createChannelMerger(2);
 stereo.channelCount=2;stereo.channelCountMode='explicit';stereo.channelInterpretation='speakers';
 let selected=null;
 return {setMode(mode){if(mode===selected)return;source.disconnect();stereo.disconnect();split.disconnect();merge.disconnect();selected=mode;
 if(mode==='stereo'){source.connect(context.destination);return;}
 source.connect(stereo);stereo.connect(split);const channel=mode==='right'?1:0;split.connect(merge,channel,0);split.connect(merge,channel,1);merge.connect(context.destination);
 }};
}
