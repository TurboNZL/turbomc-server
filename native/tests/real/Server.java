import java.io.*;

/** A Minecraft server in miniature for the CI run: says it is ready, repeats commands, stops on "stop". */
public class Server {
    public static void main(String[] args) throws Exception {
        System.out.println("[12:00:00] [Server thread/INFO]: Starting minecraft server version 1.21.4");
        System.out.println("[12:00:01] [Server thread/WARN]: This is a test server");
        System.out.println("[12:00:02] [Server thread/INFO]: Done (1.0s)! For help, type \"help\"");
        var in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            System.out.println("[12:00:03] [Server thread/INFO]: ran: " + line);
            if (line.equals("stop")) return;
        }
    }
}
