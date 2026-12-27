"""Windows receiver and two successive WSL2 senders on the private guest address."""
import ipaddress
import secrets
import subprocess
import sys

def guest(*args, **options):
    return subprocess.run(["wsl.exe", "-e", *args], check=True, **options)

def main():
    # Keep the guest up while the local subscriber reconnects.
    linux, windows = sys.argv[1:]
    address = guest("python3", "-c", """
import socket,subprocess
ip=subprocess.check_output(['hostname','-I']).split()[0].decode()
with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as s:
    s.bind((ip,0))
    print(ip+':'+str(s.getsockname()[1]))
""",capture_output=True).stdout.decode().strip()
    ip=ipaddress.IPv4Address(address.split(':')[0])
    if not ip.is_private or ip.is_loopback:
        sys.exit("Expected a private WSL IPv4 address")
    key=("".join(secrets.choice("0123456789ABCDEFGHJKMNPQRSTVWXYZ") for _ in range(12))+"\n").encode()
    with subprocess.Popen([windows,address],stdin=subprocess.PIPE) as receiver:
        try:
            receiver.stdin.write(key)
            receiver.stdin.close()
            for run in ("1","2"):
                guest(linux,address,run,input=key,timeout=15)
            if receiver.wait(timeout=15):
                raise RuntimeError("missing or unexpected pose")
        finally:
            if receiver.poll() is None:
                receiver.terminate()

if __name__=="__main__":
    main()
