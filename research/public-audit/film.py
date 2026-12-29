"""Check the delivery itself, without compiling or calling the renderer."""
import html
import json
import re
import subprocess
import sys
from pathlib import Path

root = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(__file__).resolve().parents[2]
f = root / 'docs/site/assets/film'
film = f / 'film.mp4'
page = (f.parents[1]/'concepts/film.md').read_text()
probe = json.loads(subprocess.check_output([
    'ffprobe','-v','error','-show_chapters','-show_streams','-of','json',film]))
video, sound = probe['streams'][:2]
duration = float(video['duration'])
print(video['codec_name'],video['width'],video['height'],video['nb_frames'],video['r_frame_rate'],
      duration,sound['codec_name'],sound['duration'])
chap = re.findall(r'<a href="#([^"]+)" data-film-time="([\d.]+)">\d+:\d+ (.+?)</a>',page)
assert len(chap) == len(probe['chapters']) == 17
maxdiff = 0
for (label, t, heading), entry in zip(chap,probe['chapters']):
    assert html.unescape(heading) == entry['tags']['title']
    assert f'## {html.unescape(heading)} {{#{label}}}' in page
    maxdiff = max(maxdiff, abs(float(t)-float(entry['start_time'])))
assert maxdiff < 1/30
print(len(chap),'chapter titles and targets match, maximum time rounding',round(maxdiff,4),'s')
srt = (root/'research/explainer-film/narration.srt').read_text().strip()
assert 'WEBVTT\n\n'+re.sub(r'(?<=\d),(?=\d\d\d(?: -->|\n))','.',srt)==(f/'narration.vtt').read_text().strip()
def seconds(c):
    h,m,s = c.replace(',','.').split(':')
    return 3600*int(h)+60*int(m)+float(s)
said = re.findall(r'^\| (\d+):(\d+) \| (.+) \|$',page.split('film:begin transcript')[1],re.M)
cues = srt.split('\n\n')
assert len(cues)==len(said),(len(cues),len(said))
last = 0
for i,(cue,(m,s,words)) in enumerate(zip(cues,said),1):
    which,period,*rest=cue.splitlines()
    start,end = map(seconds,period.split(' --> '))
    assert int(which)==i and last<=start<end<=duration,(i,start,end)
    if int(m)*60+int(s)!=int(start+0.001): print("Displayed second differs at",i,m,s,start)
    assert ' '.join(rest)==words, (i,rest,words)
    last=end
print(len(cues),'SRT = WebVTT = transcript. Ordered, non-overlapping, last cue ends at',last)
print('Time and text checks only. No speech recognition or evidence of circuit paths from pixels.')
