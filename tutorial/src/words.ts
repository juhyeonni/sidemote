const ko = {
  title: 'Sidemote 시작하기',
  lead: '폰을 Mac의 리모컨으로 쓰는 방법입니다. 폰에 앱을 깔 필요는 없습니다.',
  before: '처음 한 번만: Mac에서 Sidemote를 열고, 시스템 설정의 손쉬운 사용에서 Sidemote를 켠 다음 창에서 이 네트워크 허용을 누르세요. 폰과 Mac은 같은 Wi-Fi에 있어야 합니다.',
  steps: [
    ['QR을 찍어 연결하기', 'Mac에 뜬 QR을 폰 카메라로 찍고 주소를 누르세요. 연결되면 Mac의 창은 5초 뒤에 닫힙니다.'],
    ['밀어서 움직이고, 탭해서 클릭하기', '폰 화면 전체가 트랙패드입니다. 주황색 커서는 원래 마우스와 따로 움직입니다.'],
    ['스크롤하고 뒤로 가기', '오른쪽 가장자리를 위아래로 밀면 스크롤, 왼쪽 끝에서 안으로 넘기면 뒤로 갑니다.'],
    ['발표 모드로 바꾸기', '아래 바를 누르고 있다가 위로 밀면 발표 모드입니다. 탭하면 다음 장, 누른 채 움직이면 빨간 포인터가 나옵니다.'],
  ],
  after: '아래 바를 왼쪽으로 튕기면 키보드, 오른쪽은 미디어, 아래는 커서입니다. 전체 제스처는 바를 탭한 뒤 도움말에서 볼 수 있습니다.',
  camera: '사진', still: '계속 보시겠어요?', paused: '영상이 일시정지되었습니다', keep: '계속 보기',
  recipes: '오늘 뭐 먹지', dishes: [['토마토 파스타', '20분'], ['버섯 리소토', '35분'], ['감자 수프', '30분']],
  intro: '재료 다섯 가지면 충분합니다. 면을 삶는 동안 소스가 완성됩니다.',
  cook: ['물 2리터에 소금 한 큰술을 넣고 끓입니다.', '마늘을 얇게 썰어 올리브유에 약한 불로 볶습니다.', '토마토를 넣고 10분 동안 졸입니다.', '면을 포장지에 적힌 시간보다 1분 덜 삶습니다.', '면과 면수 한 국자를 소스에 넣고 버무립니다.'],
  deck: '팀 회의', year: '올해 우리가 한 일', team: '팀 회의', tripled: '3배로 늘었습니다',
}

const en: typeof ko = {
  title: 'Get started with Sidemote',
  lead: 'Use your phone as the remote for your Mac. There is nothing to install on the phone.',
  before: 'Only the first time: open Sidemote on the Mac and turn it on under Accessibility in System Settings, then press Allow this network in its window. The phone and the Mac must be on the same Wi-Fi.',
  steps: [
    ['Scan the code to connect', 'Point the phone’s camera at the code on the Mac and tap the address. The window on the Mac closes 5 seconds later.'],
    ['Slide to move, tap to click', 'The whole phone screen is a trackpad. The orange cursor moves apart from your mouse.'],
    ['Scroll and go back', 'Slide along the right edge to scroll. Swipe in from the left edge to go back.'],
    ['Switch to slides', 'Hold the bar at the bottom, then slide up. Tap for the next slide, or press and move for a red pointer.'],
  ],
  after: 'Flick the bar left for the keyboard, right for media and down for the cursor. Tap the bar and open Help for every gesture.',
  camera: 'PHOTO', still: 'Still watching?', paused: 'The video was paused', keep: 'Keep watching',
  recipes: 'What’s for dinner', dishes: [['Tomato pasta', '20 min'], ['Mushroom risotto', '35 min'], ['Potato soup', '30 min']],
  intro: 'Five ingredients are enough. The sauce is ready by the time the pasta is.',
  cook: ['Bring 2 liters of water to a boil with a tablespoon of salt.', 'Slice the garlic and soften it in olive oil over low heat.', 'Add the tomatoes and simmer for 10 minutes.', 'Cook the pasta one minute less than the packet says.', 'Toss the pasta in the sauce with a ladle of its water.'],
  deck: 'Team meeting', year: 'What we did this year', team: 'Team meeting', tripled: 'It tripled',
}

export const words = { ko, en }
