import os, pathlib, socket, subprocess, time, json

import argparse, tempfile
parser=argparse.ArgumentParser(description="Boot an isolated Android test device")
parser.add_argument("--sdk", required=True, type=pathlib.Path)
parser.add_argument("--apk", required=True, type=pathlib.Path)
parser.add_argument("--report", default="android-boot-report.json", type=pathlib.Path)
args=parser.parse_args()
sdk=args.sdk.resolve()
temporary=tempfile.TemporaryDirectory(prefix="windowbridge-test-")
avd=pathlib.Path(temporary.name)
device=avd/'WindowBridge.avd'
device.mkdir(parents=True,exist_ok=True)
(avd/'WindowBridge.ini').write_text('avd.ini.encoding=UTF-8\npath='+str(device)+'\ntarget=android-36\n')
(device/'config.ini').write_text('''AvdId=WindowBridge
avd.ini.displayname=WindowBridge
abi.type=x86_64
hw.cpu.arch=x86_64
hw.cpu.ncore=2
hw.ramSize=2048
hw.lcd.width=720
hw.lcd.height=1280
hw.lcd.density=320
hw.keyboard=yes
hw.gpu.enabled=yes
hw.gpu.mode=auto
disk.dataPartition.size=2G
image.sysdir.1=system-images/android-36/default/x86_64/
tag.id=default
tag.display=Default Android System Image
target=android-36
''')
env=os.environ.copy()
env.update(ANDROID_HOME=str(sdk),ANDROID_SDK_ROOT=str(sdk),ANDROID_AVD_HOME=str(avd))
adb=str(sdk/'platform-tools/adb')
emulator=str(sdk/'emulator/emulator')
for port in (5556,5557):
 with socket.socket() as sock:sock.bind(('127.0.0.1',port))
serial='emulator-5556'
def run(args,timeout=30):
 return subprocess.run([adb,'-s',serial,*args],env=env,text=True,capture_output=True,timeout=timeout)
report={'boot':False,'home_installed':False,'home_selected':False}
log=open(avd/'emulator-boot.log','w')
process=subprocess.Popen([emulator,'-avd','WindowBridge','-no-window','-no-audio','-no-boot-anim',
 '-no-snapshot','-gpu','swiftshader','-accel','on','-port','5556'],env=env,stdout=log,stderr=subprocess.STDOUT)
try:
 deadline=time.monotonic()+300
 while time.monotonic()<deadline:
  if process.poll() is not None:raise RuntimeError('Emulator exited: '+str(process.returncode))
  try:
   boot=run(['shell','getprop','sys.boot_completed'],8)
   if boot.returncode==0 and boot.stdout.strip()=='1':report['boot']=True;break
  except subprocess.TimeoutExpired:pass
  time.sleep(3)
 if not report['boot']:raise RuntimeError('Boot timed out')
 apk=str(args.apk.resolve())
 install=run(['install','-r',apk],90)
 report['home_installed']=install.returncode==0 and 'Success' in install.stdout
 if not report['home_installed']:raise RuntimeError('APK install failed: '+install.stdout+install.stderr)
 selection=run(['shell','cmd','package','set-home-activity','org.windowbridge.home/.HomeActivity'])
 report['selection_output']=selection.stdout.strip()
 resolved=run(['shell','cmd','package','resolve-activity','-a','android.intent.action.MAIN','-c','android.intent.category.HOME'])
 report['home_selected']='org.windowbridge.home' in resolved.stdout
 started=run(['shell','am','start','-n','org.windowbridge.home/.HomeActivity'])
 report['activity_started']=started.returncode==0 and 'Error' not in started.stdout
 report['android_version']=run(['shell','getprop','ro.build.version.release']).stdout.strip()
except Exception as e:report['error']=str(e)
finally:
 try:run(['emu','kill'],10)
 except Exception:pass
 try:process.wait(timeout=15)
 except subprocess.TimeoutExpired:process.terminate();process.wait(timeout=10)
 log.close()
 report['host_platform']=os.name
 args.report.write_text(json.dumps(report,indent=2))
 print(json.dumps(report,indent=2))
 temporary.cleanup()
if not all(report[k] for k in ('boot','home_installed','home_selected','activity_started')):
 raise SystemExit(1)
