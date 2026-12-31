'use strict';
// Shared original CBT1 registration canvas; one active surface at a time.
function createRegistrationBackground(surface){
 const cbStyle=document.createElement('style');cbStyle.textContent=".next-cbt-animated-bg {\n  background: linear-gradient(-45deg, #000000, #0a0a0a, #0f1510, #0a0f0a);\n  background-size: 400% 400%; animation: next-cbt-gradient-shift 15s ease infinite;\n}\n.next-cbt-animated-bg::before {\n  content: ''; position: absolute; top: 0; left: 0; right: 0; bottom: 0;\n  background: radial-gradient(circle at 30% 40%, rgba(118, 185, 0, 0.08) 0%, transparent 60%),\n              radial-gradient(circle at 70% 60%, rgba(0, 212, 255, 0.04) 0%, transparent 60%);\n  pointer-events: none; z-index: 0;\n}\n.next-cbt-animated-bg::after {\n  content: ''; position: absolute; top: 0; left: 0; right: 0; bottom: 0;\n  background-image: \n    radial-gradient(2px 2px at 20% 30%, rgba(118, 185, 0, 0.4), transparent),\n    radial-gradient(2px 2px at 40% 70%, rgba(118, 185, 0, 0.3), transparent),\n    radial-gradient(2px 2px at 80% 40%, rgba(0, 212, 255, 0.3), transparent),\n    radial-gradient(2px 2px at 90% 80%, rgba(0, 212, 255, 0.2), transparent);\n  background-size: 200% 200%; animation: next-cbt-float 20s linear infinite;\n  pointer-events: none; z-index: 0;\n}\n@keyframes next-cbt-gradient-shift {\n  0% { background-position: 0% 50%; }\n  50% { background-position: 100% 50%; }\n  100% { background-position: 0% 50%; }\n}\n@keyframes next-cbt-float {\n  0%,100% { transform: translateY(0px); }\n  50% { transform: translateY(-20px); }\n}\n.next-cbt-animated-bg{position:absolute;inset:0;overflow:hidden;pointer-events:none;z-index:0}.next-cbt-animated-bg canvas{position:absolute;inset:0;width:100%;height:100%;pointer-events:none;z-index:1}.next-cbt-animated-bg[data-running=\"false\"],.next-cbt-animated-bg[data-running=\"false\"]::after{animation-play-state:paused}@media(prefers-reduced-motion:reduce){.next-cbt-animated-bg,.next-cbt-animated-bg::after{animation:none}}";if(!document.getElementById('next-registration-bg-style')){cbStyle.id='next-registration-bg-style';document.head.append(cbStyle);}
 let bg=null;
 function createCbtBackground(img){
  const layer=document.createElement('div');layer.className='next-cbt-animated-bg';layer.setAttribute('aria-hidden','true');layer.dataset.running='false';const canvas=document.createElement('canvas');layer.append(canvas);const ctx=canvas.getContext('2d');if(!ctx)return null;
  let particlesArray=[],particleCount=80,hasFinePointer=true,mouse={x:null,y:null,radius:120},frame=0,last=0,visible=false,destroyed=false;
     class Particle {
      constructor() {
        this.x = Math.random() * canvas.width;
        this.y = Math.random() * canvas.height;
        this.size = Math.random() * 0.5 + 1;
        this.speedX = Math.random() * 1.2 - 0.5;
        this.speedY = Math.random() * 1.2 - 0.5;
        this.opacity = Math.random() * 0.9 + 0.4;
      }
      update() {
        this.x += this.speedX;
        this.y += this.speedY;
        if (this.x > canvas.width || this.x < 0) this.speedX *= -1;
        if (this.y > canvas.height || this.y < 0) this.speedY *= -1;
        if (mouse.x && mouse.y) {
          const dx = this.x - mouse.x;
          const dy = this.y - mouse.y;
          const distance = Math.sqrt(dx * dx + dy * dy);
          if (distance < mouse.radius) {
            const force = (mouse.radius - distance) / mouse.radius;
            const angle = Math.atan2(dy, dx);
            this.x += Math.cos(angle) * force * 3;
            this.y += Math.sin(angle) * force * 3;
            this.x += (Math.random() - 0.5) * 2;
            this.y += (Math.random() - 0.5) * 2;
          }
        }
      }
      draw() {
        ctx.fillStyle = `rgba(118, 185, 0, ${this.opacity})`;
        ctx.beginPath();
        ctx.arc(this.x, this.y, this.size, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    function initParticles() {
      particlesArray = [];
      for (let i = 0; i < particleCount; i++) particlesArray.push(new Particle());
    }

    function animateParticles() {
      if (!ctx) return;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      particlesArray.forEach(p => { p.update(); p.draw(); });
      if (hasFinePointer) {
        for (let a = 0; a < particlesArray.length; a++) {
          for (let b = a; b < particlesArray.length; b++) {
            const dx = particlesArray[a].x - particlesArray[b].x;
            const dy = particlesArray[a].y - particlesArray[b].y;
            const distance = Math.sqrt(dx * dx + dy * dy);
            if (distance < 120) {
              ctx.strokeStyle = `rgba(118, 185, 0, ${(110 - distance) / 120 * 0.95})`;
              ctx.lineWidth = 1;
              ctx.beginPath();
              ctx.moveTo(particlesArray[a].x, particlesArray[a].y);
              ctx.lineTo(particlesArray[b].x, particlesArray[b].y);
              ctx.stroke();
            }
          }
        }
      }
      
    }


 function resize(){const b=layer.getBoundingClientRect();if(b.width<1||b.height<1)return;const width=Math.max(1,Math.round(b.width)),height=Math.max(1,Math.round(b.height));if(canvas.width===width&&canvas.height===height)return;canvas.width=width;canvas.height=height;particleCount=Math.max(20,Math.min(80,Math.round(width*height*80/(1664*762))));initParticles();animateParticles()}
 function tick(now){frame=0;if(destroyed||!visible||document.hidden||surface.hidden)return;if(now-last>=32){last=now;animateParticles()}frame=requestAnimationFrame(tick)}
 const reduce=window.matchMedia('(prefers-reduced-motion: reduce)');function sync(){if(destroyed)return;const running=visible&&!document.hidden&&!surface.hidden&&!reduce.matches;layer.dataset.running=String(running);if(running&&!frame){last=0;frame=requestAnimationFrame(tick)}else if(!running&&frame){cancelAnimationFrame(frame);frame=0}}
 const io=new IntersectionObserver(e=>{visible=!!e[0]?.isIntersecting;sync()},{threshold:0.01});const ro=new ResizeObserver(resize);const vis=()=>sync();document.addEventListener('visibilitychange',vis);reduce.addEventListener('change',vis);img.parentElement.append(layer);img.style.visibility='hidden';ro.observe(layer);io.observe(layer);resize();
 return {img,layer,sync,dispose(){destroyed=true;if(frame)cancelAnimationFrame(frame);io.disconnect();ro.disconnect();document.removeEventListener('visibilitychange',vis);reduce.removeEventListener('change',vis);img.style.visibility='';layer.remove()}}
 }

 const reduceMotion=window.matchMedia('(prefers-reduced-motion: reduce)');let queued=false,disposed=false;
 function disposeLayer(){if(bg){bg.dispose();bg=null;}}
 function syncNow(){
  if(disposed)return;
  // A visible selected marquee owns at most one canvas. Hidden pages/slides,
  // reduced motion and document suspension restore the exact static image.
  const img=!surface.hidden&&!document.hidden&&!reduceMotion.matches&&surface.isConnected?[...surface.querySelectorAll('nv-hig-marquee img[src="assets/img/next-cbt1.png"]')].find(el=>{const b=el.getBoundingClientRect();return el.isConnected&&b.width>0&&b.height>0;}):null;
  if(bg&&(!img||img!==bg.img||!bg.layer.isConnected))disposeLayer();
  if(img&&!bg)bg=createCbtBackground(img);
  bg?.sync();
 }
 function schedule(){if(disposed||queued)return;queued=true;queueMicrotask(()=>{queued=false;syncNow();});}
 const watch=new MutationObserver(schedule);watch.observe(surface,{subtree:true,childList:true,attributes:true,attributeFilter:['hidden','class','src']});
 document.addEventListener('visibilitychange',schedule);reduceMotion.addEventListener('change',schedule);
 window.addEventListener('pagehide',dispose);
 function dispose(){if(disposed)return;disposed=true;disposeLayer();watch.disconnect();document.removeEventListener('visibilitychange',schedule);reduceMotion.removeEventListener('change',schedule);window.removeEventListener('pagehide',dispose);}
 schedule();return {sync:schedule,dispose};

}
module.exports=createRegistrationBackground;
