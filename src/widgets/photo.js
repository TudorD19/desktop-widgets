// Shows your chosen photo. If you pick several, it slowly fades between them.
const $ = (id) => document.getElementById(id);
let photos = [];
let index = 0;
let front = $('a');
let back = $('b');
let timer = null;
let intervalSec = 15;

function show(url) {
  back.style.backgroundImage = `url("${url}")`;
  back.classList.add('on');
  front.classList.remove('on');
  [front, back] = [back, front];
}

function apply(s) {
  const changed = JSON.stringify(s.photos) !== JSON.stringify(photos) || s.photoInterval !== intervalSec;
  if (!changed) return;
  photos = s.photos || [];
  intervalSec = s.photoInterval || 15;
  clearInterval(timer);
  $('hint').classList.toggle('hidden', photos.length > 0);
  if (!photos.length) {
    front.classList.remove('on');
    back.classList.remove('on');
    return;
  }
  index = 0;
  show(photos[0]);
  if (photos.length > 1) {
    timer = setInterval(() => {
      index = (index + 1) % photos.length;
      show(photos[index]);
    }, intervalSec * 1000);
  }
}

$('choose').onclick = () => window.widgets.choosePhotos();
window.widgets.getSettings().then(apply);
window.widgets.onSettings(apply);
